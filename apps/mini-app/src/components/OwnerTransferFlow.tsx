import { SafeDialog } from "./SafeDialog";
import { useLayoutEffect, useRef, useState, type ComponentProps, type FormEvent } from "react";
import { callContract, newIdempotencyKey, newRequestId } from "../api/client";
import { offer, type AuthorizeOwner, type OwnerGrant } from "../api/ownerTransfer";
import type { ActiveFactor } from "../api/personalFactors";
import { ftRequest } from "../api/ftRequest";
import { OwnerTransfer } from "./OwnerTransfer";

export type PendingOwnerApproval = {
  command: typeof offer;
  state: "PENDING";
  permitted: boolean;
  tenant: string;
  reviewer: string;
  owner: string;
  recipient: string;
  projectName: string;
  ownerName: string;
  recipientName: string;
  version: number;
  approvalId: string;
  intentId: string;
  expiresAtMs: number;
};

export type RevocableOwnerApproval = Omit<PendingOwnerApproval, "state"> & {
  state: "APPROVED";
};

export type OwnerTransferFlowProps = Omit<ComponentProps<typeof OwnerTransfer>, "authorize"> & {
  pending?: readonly PendingOwnerApproval[];
  revocable?: readonly RevocableOwnerApproval[];
  onReview: (outcome: "APPROVED" | "REVOKED" | "unknown") => void;
};

type Session = {
  grant: OwnerGrant;
  key: string;
  signal: AbortSignal;
  resolve: (value: Awaited<ReturnType<AuthorizeOwner>>) => void;
};
type Challenge = { intent: string; challenge: string; factors: ActiveFactor[]; until: number };
type Approval = { intent: string; proof: string; approval: string; until: number };
const valid = (v: unknown): v is string => typeof v === "string" && !!v.trim() && v.length <= 128;
const scope = (tenant_id: string) => ({ kind: "TENANT", tenant_id });

function expiration(value: unknown) {
  const ms = typeof value === "number" ? value * 1000 : Date.parse(String(value));
  if (!Number.isSafeInteger(ms) || ms <= Date.now()) throw Error();
  return ms;
}

async function assurance(op: "establish" | "approve", tenant: string,
  input: Record<string, unknown>, signal: AbortSignal) {
  if (signal.aborted) throw Error();
  const request_id = newRequestId();
  const response = await callContract<Record<string, unknown>>(`CR-14.assurance.${op}.v1`,
    { request_id, scope: scope(tenant), input }, { mutation: true, signal });
  if (signal.aborted || response.request_id !== request_id || !response.result) throw Error();
  return response.result;
}

function intent(g: OwnerGrant, key: string) {
  return { command_id: g.command, request: {
    scope: scope(g.tenant),
    input: g.command === offer ? { recipient_selector: g.selector } : { transfer_id: g.transferId },
    expected_version: g.version, idempotency_key: key,
  } };
}

export function OwnerTransferFlow(props: OwnerTransferFlowProps) {
  return <Flow key={JSON.stringify([props.tenant, props.actor, props.revision])} {...props} />;
}

function Flow({ pending, revocable, onReview, ...panel }: OwnerTransferFlowProps) {
  const [session, setSession] = useState<Session>();
  const authorize: AuthorizeOwner = (grant, key, signal) => new Promise(resolve => {
    if (signal.aborted) return resolve(null);
    const close = () => {
      signal.removeEventListener("abort", cancel);
      setSession(old => old?.key === key ? undefined : old);
    };
    const cancel = () => { close(); resolve(null); };
    signal.addEventListener("abort", cancel, { once: true });
    setSession({ grant, key, signal, resolve: result => { close(); resolve(result); } });
  });
  function assigned(p: PendingOwnerApproval | RevocableOwnerApproval) {
    return p.permitted === true && p.command === offer &&
      p.tenant === panel.tenant && p.reviewer === panel.actor &&
      new Set([p.owner, p.recipient, p.reviewer]).size === 3 &&
      [p.tenant, p.owner, p.recipient, p.reviewer, p.intentId, p.approvalId].every(valid) &&
      [p.ownerName, p.recipientName, p.projectName].every(n => typeof n === "string" && n.trim()) &&
      Number.isSafeInteger(p.version) && p.version > 0 && Number.isSafeInteger(p.expiresAtMs) &&
      p.expiresAtMs > Date.now();
  }
  return <>
    <OwnerTransfer {...panel} authorize={authorize} />
    {session && <Verification key={session.key} session={session} en={panel.en} />}
    {pending?.filter(p => assigned(p) && p.state === "PENDING").map(p =>
      <Review key={JSON.stringify(p)} row={p} en={panel.en} done={onReview} />)}
    {revocable?.filter(p => assigned(p) && p.state === "APPROVED" &&
      !pending?.some(other => other.approvalId === p.approvalId)).map(p =>
      <Revoke key={JSON.stringify(p)} row={p} en={panel.en} done={onReview} />)}
  </>;
}

function Verification({ session, en }: { session: Session; en: boolean }) {
  const { grant: g, key, signal, resolve } = session;
  const [step, update] = useState<Challenge | Approval>();
  const [busy, wait] = useState(false);
  const [message, report] = useState("");
  const lock = useRef(false);
  const until = step?.until ?? g.expiresAtMs;
  useLayoutEffect(() => {
    const timer = window.setTimeout(() => resolve(null), until - Date.now());
    return () => window.clearTimeout(timer);
  }, [until, resolve]);

  async function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (lock.current || signal.aborted) return;
    const form = new FormData(e.currentTarget);
    e.currentTarget.reset();
    lock.current = true;
    wait(true);
    report("");
    try {
      if (Date.now() >= until) return resolve(null);
      const base = { command: g.command, actor: g.actor, key };
      if (step && "approval" in step) {
        const r = await ftRequest<Record<string, unknown>>("projects", {
          op: "owner_status", project_id: g.tenant, approval_id: step.approval, intent_id: step.intent,
        }, signal);
        const b = r.binding as Record<string, unknown> | undefined;
        if (r.record_kind !== "APPROVAL" || r.reference_id !== step.approval ||
            b?.intent_id !== step.intent || b.scope_kind !== "TENANT" || b.tenant_id !== g.tenant ||
            b.requester_subject_id !== g.actor) throw Error();
        const expiresAtMs = Math.min(until, expiration(r.expires_at));
        if (r.state === "PENDING") return report(en ? "Still pending" : "Одобрение ещё не получено");
        if (r.state !== "APPROVED" || !valid(b.approver_subject_id) ||
            [g.actor, g.recipient].includes(b.approver_subject_id)) return resolve(null);
        return resolve({ ...base, proof: step.proof, approval: step.approval, expiresAtMs });
      }
      const target = intent(g, key);
      if (!step) {
        const list = await ftRequest<{ project_id: string; factors: ActiveFactor[] }>("projects",
          { op: "owner_factors", project_id: g.tenant }, signal);
        const factors = list.factors;
        if (list.project_id !== g.tenant || !Array.isArray(factors) ||
            !factors.every(f => valid(f?.factor_id) && f.version === 1) ||
            new Set(factors.map(f => f.factor_id)).size !== factors.length) throw Error();
        if (!factors.length) return report(en ? "No active factor" : "Нет активного фактора");
        const r = await assurance("establish", g.tenant, { op: "confirm", ...target }, signal);
        if (r.next_action !== "PROVE" || !valid(r.intent_id) || !valid(r.challenge_id)) throw Error();
        return update({ challenge: r.challenge_id, intent: r.intent_id, factors,
          until: Math.min(until, expiration(r.expires_at)) });
      }
      const factor_id = form.get("factor");
      if (!step.factors.some(f => f.factor_id === factor_id)) throw Error();
      const r = await assurance("establish", g.tenant, { op: "prove", ...target,
        challenge_id: step.challenge, factor_id, credential: form.get("credential") }, signal);
      if (r.intent_id !== step.intent || r.state !== "ACTIVE" || !valid(r.proof_id) ||
          r.reference_id !== r.proof_id) throw Error();
      const expiresAtMs = Math.min(g.expiresAtMs, expiration(r.expires_at));
      if (g.command !== offer) {
        if (r.next_action !== "PROCEED" || r.approval_id != null || r.approval_status === "PENDING") throw Error();
        return resolve({ ...base, proof: r.proof_id, expiresAtMs });
      }
      if (r.next_action !== "APPROVE" || r.approval_status !== "PENDING" || !valid(r.approval_id)) throw Error();
      update({ proof: r.proof_id, approval: r.approval_id, intent: step.intent, until: expiresAtMs });
    } catch {
      report(en ? "Verification unavailable. Check status or cancel." : "Подтверждение недоступно. Проверьте статус или отмените действие.");
    } finally {
      lock.current = false;
      wait(false);
    }
  }

  return <SafeDialog open title={en ? "Verify ownership transfer" : "Подтверждение передачи"}
    closeOnBackdrop={false} onClose={() => { if (!lock.current) resolve(null); }}>
    <form className="r4-form s3-scope" onSubmit={submit}>
      <strong>{g.projectName || g.tenant}</strong>
      <p>{g.ownerName || g.owner} → {g.recipientName || g.recipient}</p>
      <p className="r4-hint">{en ? "Confirm by" : "Подтвердите до"} {new Date(until).toLocaleString(en ? "en-GB" : "ru-RU")}</p>
    {step && "factors" in step && <>
      <label>{en ? "Factor" : "Фактор"}<select name="factor" required>
        {step.factors.map((f, i) => <option key={f.factor_id} value={f.factor_id}>
          {en ? "Factor" : "Фактор"} {i + 1}</option>)}
      </select></label>
      <Credential en={en} />
    </>}
    {step && "approval" in step && <p>{en ? "Waiting for independent approval. Checking an approved request submits the transfer offer."
      : "Ожидается независимое одобрение. Если оно получено, проверка отправит предложение о передаче."}</p>}
    {message && <p role="status">{message}</p>}
    <button className="r4-primary" type="submit" disabled={busy}>{!step ? (en ? "Start verification" : "Начать подтверждение")
      : "approval" in step ? (en ? "Check status" : "Проверить статус") : (en ? "Confirm" : "Подтвердить")}</button>
    <button className="r4-secondary" type="button" disabled={busy} onClick={() => resolve(null)}>{en ? "Cancel" : "Отменить"}</button>
  </form></SafeDialog>;
}

function Credential({ en }: { en: boolean }) {
  return <label>{en ? "Factor credential" : "Подтверждение фактора"}
    <input type="password" name="credential" autoComplete="off" required /></label>;
}

function Review({ row, en, done }: { row: PendingOwnerApproval; en: boolean; done: OwnerTransferFlowProps["onReview"] }) {
  const [status, setStatus] = useState<"ready" | "busy" | "APPROVED" | "unknown" | "expired">("ready");
  const active = useRef<AbortController | null>(null);
  useLayoutEffect(() => {
    const timer = window.setTimeout(() => setStatus("expired"), row.expiresAtMs - Date.now());
    return () => { window.clearTimeout(timer); active.current?.abort(); };
  }, [row.expiresAtMs]);
  async function approve(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (active.current || Date.now() >= row.expiresAtMs) return;
    const form = new FormData(e.currentTarget);
    e.currentTarget.reset();
    const controller = new AbortController();
    active.current = controller;
    setStatus("busy");
    let result: "APPROVED" | "unknown" = "unknown";
    try {
      const r = await assurance("approve", row.tenant, { op: "approve", approval_id: row.approvalId,
        credential: form.get("credential") }, controller.signal);
      if (r.approval_id === row.approvalId && r.state === "APPROVED" && r.next_action === "PROCEED")
        result = "APPROVED";
    } catch { /* Refresh the server projection before allowing another decision. */ }
    if (!controller.signal.aborted) {
      setStatus(result);
      done(result);
    }
  }
  if (status === "expired") return null;
  return <form className="r4-form s3-scope" onSubmit={approve}>
    <h3>{en ? "Review ownership transfer" : "Согласование передачи владения"}</h3>
    <p><bdi>{row.projectName}</bdi> · {new Date(row.expiresAtMs).toLocaleString()}</p>
    <p><bdi>{row.ownerName}</bdi> → <bdi>{row.recipientName}</bdi></p>
    {status === "ready" && <><Credential en={en} />
      <button className="r4-danger" type="submit">{en ? "Approve transfer" : "Одобрить передачу"}</button></>}
    {status === "APPROVED" && <p role="status">{en ? "Approved" : "Одобрено"}</p>}
    {status === "unknown" && <button type="button" onClick={() => done("unknown")}>
      {en ? "Refresh status" : "Обновить статус"}</button>}
  </form>;
}

function revokeRequest(row: RevocableOwnerApproval) {
  return {
    request_id: newRequestId(),
    scope: scope(row.tenant),
    input: { approval_id: row.approvalId, reason_code: "REVIEWER_WITHDRAWAL" },
    expected_version: 2,
    idempotency_key: newIdempotencyKey(),
  };
}

type RevokeStep = {
  request: ReturnType<typeof revokeRequest>;
  challenge: string;
  intent: string;
  until: number;
};

function Revoke({ row, en, done }: {
  row: RevocableOwnerApproval;
  en: boolean;
  done: OwnerTransferFlowProps["onReview"];
}) {
  const [step, advance] = useState<RevokeStep>();
  const [status, setStatus] = useState<"ready" | "busy" | "failed" | "expired" | "finished">("ready");
  const active = useRef<AbortController | null>(null);
  const until = step?.until ?? row.expiresAtMs;
  useLayoutEffect(() => {
    const timer = window.setTimeout(() => setStatus("expired"), until - Date.now());
    return () => {
      window.clearTimeout(timer);
      active.current?.abort();
    };
  }, [until]);

  async function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (active.current || Date.now() >= until || status === "finished") return;
    const controller = new AbortController();
    active.current = controller;
    const { signal } = controller;
    const request = step?.request ?? revokeRequest(row);
    const base = { op: "owner_revoke", project_id: row.tenant, request };
    setStatus("busy");
    let applying = false;
    let outcome: "REVOKED" | "unknown" | undefined;
    try {
      if (!step) {
        const r = await ftRequest<Record<string, unknown>>("projects",
          { ...base, phase: { kind: "confirm" } }, signal);
        if (signal.aborted) return;
        if (r.next_action !== "PROVE" || !valid(r.intent_id) || !valid(r.challenge_id)) throw Error();
        advance({ request, challenge: r.challenge_id, intent: r.intent_id,
          until: Math.min(row.expiresAtMs, expiration(r.expires_at)) });
        setStatus("ready");
        return;
      }
      const proof = ftRequest<Record<string, unknown>>("projects", {
        ...base, phase: { kind: "prove", challenge_id: step.challenge,
          credential: new FormData(e.currentTarget).get("credential") },
      }, signal);
      e.currentTarget.reset();
      const r = await proof;
      if (signal.aborted) return;
      if (r.next_action !== "PROCEED" || r.intent_id !== step.intent || !valid(r.proof_id) ||
          Math.min(until, expiration(r.expires_at)) <= Date.now()) throw Error();
      applying = true;
      const result = await ftRequest<Record<string, unknown>>("projects", {
        ...base, request: { ...request, security_references: { proof_id: r.proof_id } },
        phase: { kind: "apply" },
      }, signal);
      if (result.approval_id !== row.approvalId || result.version !== 3 || result.state !== "REVOKED")
        throw Error();
      outcome = "REVOKED";
    } catch {
      if (signal.aborted) return;
      if (applying) outcome = "unknown";
      else {
        advance(undefined);
        setStatus("failed");
      }
    } finally {
      active.current = null;
    }
    if (outcome && !signal.aborted) {
      setStatus("finished");
      done(outcome);
    }
  }

  if (status === "expired" || status === "finished") return null;
  const busy = status === "busy";
  return <form className="stack-sm s3-scope" onSubmit={submit} aria-busy={busy}>
    <h3>{en ? "Your approval of ownership transfer" : "Ваше одобрение передачи владения"}</h3>
    <p><bdi>{row.projectName}</bdi> · {en ? "Project version" : "Версия проекта"} {row.version}</p>
    <p><bdi>{row.ownerName}</bdi> → <bdi>{row.recipientName}</bdi></p>
    <p>{en ? "Valid until" : "Действует до"} {new Date(until).toLocaleString(en ? "en-GB" : "ru-RU")}</p>
    {status === "failed" && <p role="alert">{en ? "Verification failed. Refresh the requests."
      : "Не удалось подтвердить отзыв. Обновите заявки."}</p>}
    {step && <>
      <p>{en ? "After revocation this approval cannot be used for the transfer."
        : "После отзыва это одобрение нельзя будет использовать для передачи владения."}</p>
      <fieldset disabled={busy}><Credential en={en} /></fieldset>
    </>}
    <button type="submit" disabled={busy}>{step
      ? (en ? "Confirm revocation" : "Подтвердить отзыв")
      : (en ? "Revoke my approval" : "Отозвать моё одобрение")}</button>
    {step && <button type="button" disabled={busy} onClick={() => advance(undefined)}>
      {en ? "Cancel" : "Отменить"}</button>}
  </form>;
}
