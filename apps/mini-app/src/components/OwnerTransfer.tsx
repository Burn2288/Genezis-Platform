import { useLayoutEffect, useRef, useState } from "react";
import { eligible, offer, submitOwner, type AuthorizeOwner, type OwnerGrant } from "../api/ownerTransfer";

type Props = {
  tenant: string;
  actor: string;
  en: boolean;
  grants: readonly OwnerGrant[];
  revision?: string | number;
  authorize: AuthorizeOwner;
  finish: (state: "PENDING_ACCEPTANCE" | "COMPLETED" | "unknown") => void;
};

export function OwnerTransfer(props: Props) {
  return <Panel key={JSON.stringify([props.tenant, props.actor, props.revision])} {...props} />;
}

function Panel({ tenant, actor, grants, en, authorize, finish }: Props) {
  const [selection, select] = useState("");
  const [pending, setPending] = useState(false);
  const [unknown, setUnknown] = useState(false);
  const [tick, refresh] = useState(0);
  const choices = (grants ?? []).filter(g => g.tenant === tenant && g.actor === actor && eligible(g));
  const deadline = Math.min(...choices.map(g => g.expiresAtMs));
  useLayoutEffect(() => {
    if (!Number.isFinite(deadline)) return;
    const timer = window.setTimeout(() => refresh(n => n + 1),
      Math.min(deadline - Date.now(), 2147483647));
    return () => window.clearTimeout(timer);
  }, [deadline, tick]);
  if (!choices.length || typeof authorize !== "function") return null;
  const keys = choices.map(g => JSON.stringify(g));
  const index = selection ? keys.indexOf(selection) : choices.length === 1 ? 0 : -1;
  const selected = choices[index];
  if (unknown) return <div role="status">
    <p>{en ? "Outcome unknown. Refresh before taking further action." : "Результат неизвестен. Обновите данные перед следующим действием."}</p>
    <button type="button" onClick={() => finish("unknown")}>{en ? "Refresh" : "Обновить"}</button>
  </div>;
  return <>
    {(choices.length > 1 || !selected) && <label>
      {en ? "Ownership transfer" : "Передача владения"}
      <select disabled={pending} value={index}
        onChange={e => select(keys[Number(e.target.value)])}>
        <option value={-1} disabled>{en ? "Select a transfer" : "Выберите передачу"}</option>
        {choices.map((g, i) => <option key={i} value={i}>
          {g.ownerName?.trim() || g.owner} → {g.recipientName?.trim() || g.recipient}
        </option>)}
      </select>
    </label>}
    {selected && <Confirmation key={keys[index]} grant={selected} en={en} authorize={authorize}
      setPending={setPending} finish={state => {
        if (state === "unknown") setUnknown(true);
        finish(state);
      }} />}
  </>;
}

function Confirmation({ grant: g, en, authorize, finish, setPending }:
  Pick<Props, "en" | "authorize" | "finish"> & { grant: OwnerGrant; setPending: (busy: boolean) => void }) {
  const [denied, setDenied] = useState(false);
  const [checked, check] = useState(false);
  const [busy, setBusy] = useState(false);
  const active = useRef<AbortController | null>(null);
  useLayoutEffect(() => () => {
    active.current?.abort();
    setPending(false);
  }, [setPending]);

  const initiating = g.command === offer;
  const title = initiating ? (en ? "Offer ownership" : "Предложить передачу владения")
    : (en ? "Accept ownership" : "Принять владение");
  async function confirm() {
    if (!checked || active.current || !eligible(g)) return;
    const controller = new AbortController();
    active.current = controller;
    setBusy(true);
    setPending(true);
    setDenied(false);
    const result = await submitOwner(Object.freeze({ ...g }), authorize, controller.signal)
      .catch(() => "unknown" as const);
    if (controller.signal.aborted) return;
    if (result && result !== "denied") return finish(result);
    setDenied(true);
    setPending(false);
    active.current = null;
    check(false);
    setBusy(false);
  }

  const deadline = new Date(g.expiresAtMs);
  return <section className="r4-form s3-scope" aria-label={title} aria-busy={busy}>
    <h3>{title}</h3>
    <p>{en ? "Project" : "Проект"} <bdi>{g.projectName?.trim() || g.tenant}</bdi></p>
    <details><summary>{en ? "Details" : "Подробности"}</summary>{en ? "Version" : "Версия"} {g.version}</details>
    <p>{en ? "Owner" : "Владелец"} <bdi>{g.ownerName?.trim() || g.owner}</bdi> → {en ? "Recipient" : "Адресат"} <bdi>{g.recipientName?.trim() || g.recipient}</bdi></p>
    <p>{en ? "Valid until" : "Действует до"} <time dateTime={deadline.toISOString()}>
      {deadline.toLocaleString(en ? "en" : "ru", { timeZoneName: "short" })}</time></p>
    <p><strong>{initiating
      ? (en ? "Ownership changes only when the recipient accepts." : "Владелец сменится только после принятия заявки адресатом.")
      : (en ? "Acceptance immediately changes the project owner." : "После принятия владелец проекта сразу сменится.")}</strong>{" "}
      {en ? "The former owner’s delegated access will be revoked and pending invitations cancelled."
        : "Права, выданные по цепочке прежнего владельца, будут отозваны, а ожидающие приглашения отменены."}</p>
    {denied && <p role="alert">{en ? "Action declined or cancelled. Check your permissions." : "Действие отклонено или отменено. Проверьте права."}</p>}
    <label><input type="checkbox" checked={checked} disabled={busy} onChange={e => check(e.target.checked)} />
      {en ? "I verified the recipient and understand the consequences" : "Я проверил адресата и понимаю последствия"}</label>
    <button className="r4-danger" type="button" disabled={!checked || busy} onClick={confirm}>{title}</button>
  </section>;
}
