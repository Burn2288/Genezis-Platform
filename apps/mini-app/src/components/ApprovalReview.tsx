import { useEffect, useRef, useState, type FormEvent } from "react";
import { callContract, newIdempotencyKey, newRequestId } from "../api/client";

type Scope = { kind: "GLOBAL_OWNER" } | { kind: "TENANT"; tenant_id: string };
type Request = {
  scope: Scope; request_id: string; idempotency_key: string; expected_version: number;
  input: { approval_id: string } & ({ intent_id: string; decision: "APPROVE" } | { reason_code: string });
};
type Pending = { request: Request; challenge: string; expires: number; proof?: string };
const approve = "CR-14.assurance.approve.v1";
const revoke = "CR-14.assurance.approval.revoke.v1";
const valid = (s: unknown): s is string => typeof s === "string" && !!s.trim() && s.length <= 128;

// Mount with a key tied to the authenticated session and current scope.
export function ApprovalReview({ ru, scope }: { ru: boolean; scope: Scope }) {
  const t = (r: string, e: string) => ru ? r : e;
  const [withdraw, setWithdraw] = useState(false);
  const [pending, setPending] = useState<Pending>();
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const active = useRef<AbortController | null>(null);
  useEffect(() => () => active.current?.abort(), []);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (active.current) return;
    const form = event.currentTarget;
    const data = new FormData(form);
    const secret = form.querySelector<HTMLInputElement>('input[type="password"]');
    if (secret) secret.value = "";
    const field = (name: string) => String(data.get(name) ?? "").trim();
    const { signal } = active.current = new AbortController();
    setBusy(true);
    setMessage("");
    async function send(command: string, body: { request_id: string }) {
      const response = await callContract<Record<string, unknown>>(command, body, { mutation: true, signal });
      if (signal.aborted || response.request_id !== body.request_id) throw Error();
      return response.result;
    }
    try {
      const approval_id = field("approval");
      const request: Request = pending?.request ?? {
        scope, request_id: newRequestId("review"), idempotency_key: newIdempotencyKey("review"),
        expected_version: Number(field("version")),
        input: withdraw ? { approval_id, reason_code: field("reason") }
          : { approval_id, intent_id: field("intent"), decision: "APPROVE" },
      };
      const command_id = withdraw ? revoke : approve;
      if (!Object.values(request.input).every(valid)) throw Error();
      if (pending && pending.expires <= Date.now() && !pending.proof) {
        setPending(undefined);
        setMessage(t("Срок истёк. Начните заново.", "Expired. Start again."));
        return;
      }
      let proof = pending?.proof;
      if (!proof) {
        const input = pending ? { op: "prove", command_id, request, challenge_id: pending.challenge,
          factor_id: field("factor"), credential: data.get("credential") } : { op: "confirm", command_id, request };
        const body = { scope, request_id: newRequestId("review-step"), input };
        const result = await send("CR-14.assurance.establish.v1", body);
        const expires = typeof result.expires_at === "number" ? result.expires_at * 1000 : Date.parse(String(result.expires_at));
        if (!(expires > Date.now())) throw Error();
        if (!pending) {
          if (result.next_action !== "PROVE" || !valid(result.challenge_id)) throw Error();
          setPending({ request, challenge: result.challenge_id, expires });
          return;
        }
        if (result.next_action !== "PROCEED" || !valid(result.proof_id) || result.state !== "ACTIVE") throw Error();
        proof = result.proof_id;
        setPending({ ...pending, expires, proof });
      }
      const body = { ...request, security_references: { proof_id: proof } };
      const result = await send(command_id, body);
      if (result.version !== request.expected_version + 1 ||
          (withdraw ? result.state !== "REVOKED" || result.approval_id !== request.input.approval_id
            : result.state !== "APPROVED" || result.reference_id !== request.input.approval_id ||
              !Number.isFinite(Date.parse(String(result.expires_at))))) throw Error();
      setMessage((withdraw ? t("Отозвано", "Revoked") : t("Одобрено", "Approved")) +
        " · " + request.input.approval_id + t(" · версия ", " · version ") + result.version);
      setPending(undefined);
      form.reset();
    } catch {
      if (!signal.aborted) setMessage(t("Результат не подтверждён. Проверьте статус и версию запроса.",
        "Result unconfirmed. Check the request status and version."));
    } finally {
      active.current = null;
      if (!signal.aborted) setBusy(false);
    }
  }

  const action = withdraw ? t("Отозвать одобрение", "Revoke approval") : t("Одобрить запрос", "Approve request");
  return <section>
    <h3>{t("Независимое подтверждение", "Independent approval")}</h3>
    <form autoComplete="off" onSubmit={submit}>
      <fieldset disabled={busy || !!pending}>
        <label>{t("Действие", "Action")}
          <select value={withdraw ? revoke : approve} onChange={e => {
            setWithdraw(e.target.value === revoke);
            setMessage("");
          }}>
            <option value={approve}>{t("Одобрить запрос", "Approve request")}</option>
            <option value={revoke}>{t("Отозвать одобрение", "Revoke approval")}</option>
          </select>
        </label>
        <label>{t("ID запроса", "Approval ID")}<input required name="approval" maxLength={128} /></label>
        <label>{t("Версия", "Version")}<input required name="version" type="number" min={1} max={withdraw ? 2 : 1} /></label>
        {withdraw ? <label key="reason">{t("Код причины", "Reason code")}<input required name="reason" maxLength={128} /></label>
          : <label key="intent">{t("ID действия", "Intent ID")}<input required name="intent" maxLength={128} /></label>}
      </fieldset>
      {pending && !pending.proof && <fieldset disabled={busy}>
        <label>{t("ID фактора", "Factor ID")}<input name="factor" required maxLength={128} /></label>
        <label>{t("Код подтверждения", "Credential")}<input required type="password" name="credential" autoComplete="one-time-code" /></label>
      </fieldset>}
      <button disabled={busy}>{pending?.proof ? t("Повторить запрос", "Retry request") :
        pending ? action : t("Перейти к подтверждению", "Continue to verification")}</button>
      {pending && <button type="button" disabled={busy} onClick={() => {
        setPending(undefined);
        setMessage("");
      }}>{t("Начать заново", "Start again")}</button>}
      <p role="status">{message}</p>
    </form>
  </section>;
}
