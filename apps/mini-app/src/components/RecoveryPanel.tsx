import { useEffect, useRef, useState, type FormEvent } from "react";
import { callContract, isApiError, newIdempotencyKey, newRequestId } from "../api/client";
import { useHome } from "../state/homeContext";

const scope = { kind: "GLOBAL_OWNER" };
const decide = "CR-14.assurance.recovery.decide.v1";
const valid = (v: unknown): v is string => typeof v === "string" && !!v.trim() && v.length <= 128;
type Action = "start" | "authorization.read" | "decide";
type Decision = {
  request_id: string; scope: typeof scope; expected_version: number; idempotency_key: string;
  input: { recovery_id: string; decision: string; reason_code: string };
};
type Pending = { request: Decision; challenge: string; expires: number; proof?: string; approval?: string };
type Result = {
  state: string; reference_id: string; expires_at: string; version: number;
  recovery_authorization_id: string | null; recovery_id: string; review_count: number;
  challenge_id: string; next_action: string; approval_status: string; proof_id: string; approval_id: string;
};

function RecoveryForm({ ru, action }: { ru: boolean; action: Action }) {
  const t = (r: string, e: string) => ru ? r : e;
  const [busy, wait] = useState(false);
  const [message, output] = useState("");
  const [error, fail] = useState("");
  const [pending, setPending] = useState<Pending>();
  const active = useRef<AbortController | null>(null);
  const retry = useRef<{ caseId: string; key: string } | undefined>(undefined);
  useEffect(() => () => active.current?.abort(), []);
  const review = action === "decide";
  const start = action === "start";
  const title = start ? t("Запросить восстановление", "Request recovery")
    : review ? t("Рассмотреть запрос", "Review request") : t("Узнать результат", "Check result");

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (active.current) return;
    const form = event.currentTarget;
    const values = new FormData(form);
    const field = (key: string) => String(values.get(key) ?? "").trim();
    const credential = form.querySelector<HTMLInputElement>('input[name="credential"]');
    if (credential) credential.value = "";
    const controller = new AbortController();
    const { signal } = controller;
    active.current = controller;
    wait(true);
    output("");
    fail("");
    const request_id = newRequestId("recovery");
    async function send(command: string, body: { request_id: string }, mutation = true) {
      const response = await callContract<Result>(command, body, { mutation, signal });
      if (signal.aborted || response.request_id !== body.request_id) throw Error();
      return response.result;
    }
    try {
      if (start) {
        const caseId = field("case");
        if (retry.current?.caseId !== caseId) retry.current = { caseId, key: newIdempotencyKey("recovery") };
        const body = { request_id, scope, expected_version: 1, idempotency_key: retry.current.key,
          input: { case_id: caseId, recovery_receipt_id: field("receipt") } };
        const r = await send("CR-14.assurance.recovery.start.v1", body);
        if (r.state !== "PENDING_REVIEW" || !valid(r.reference_id) || r.version !== 1 ||
            !Number.isFinite(Date.parse(r.expires_at))) throw Error();
        form.reset();
        retry.current = undefined;
        output(t("Заявка ожидает рассмотрения. Номер ", "Pending review. Reference ") + r.reference_id +
          t(". Срок действия до ", ". Expires ") + new Date(r.expires_at).toLocaleString(ru ? "ru" : "en"));
      } else if (!review) {
        const key = field("authorization");
        const body = { request_id, scope, input: { recovery_authorization_id: key } };
        const r = await send("CR-14.assurance.recovery.authorization.read.v1", body, false);
        if (r.recovery_authorization_id !== key || !Number.isFinite(Date.parse(r.expires_at))) throw Error();
        const labels = new Map([
          ["ISSUED", t("Разрешена повторная регистрация фактора до ", "Factor reenrollment allowed until ") +
            new Date(r.expires_at).toLocaleString(ru ? "ru" : "en")],
          ["CONSUMED", t("Разрешение использовано.", "Permission used.")],
          ["EXPIRED", t("Срок действия разрешения истёк.", "Permission expired.")],
          ["REVOKED", t("Разрешение отозвано.", "Permission revoked.")],
        ]);
        const label = labels.get(r.state);
        if (!label) throw Error();
        output(label);
      } else {
        if (pending && pending.expires <= Date.now()) throw Error();
        const request = pending?.request ?? { request_id, scope, expected_version: Number(field("version")),
          idempotency_key: newIdempotencyKey("decision"),
          input: { recovery_id: field("case"), decision: field("decision"), reason_code: field("reason") } };
        if (pending?.proof && pending.approval) {
          const body = { ...request, security_references: { proof_id: pending.proof, approval_ids: [pending.approval] } };
          const r = await send(decide, body);
          const expected = request.input.decision === "REJECT" ? "REJECTED" :
            request.expected_version === 1 ? "PENDING_REVIEW" : "APPROVED";
          if (r.recovery_id !== request.input.recovery_id || r.state !== expected ||
              r.version !== request.expected_version + 1 || r.review_count !== request.expected_version ||
              (expected === "APPROVED" ? !valid(r.recovery_authorization_id) : r.recovery_authorization_id !== null)) throw Error();
          setPending(undefined);
          output(expected === "REJECTED" ? t("Заявка отклонена.", "Request rejected.") :
            expected === "APPROVED" ? t("Восстановление одобрено.", "Recovery approved.") :
            t("Первое решение принято. Нужен второй независимый проверяющий.", "First review recorded. A second independent reviewer is required."));
        } else {
          const input = pending ? { op: "prove", command_id: decide, request, challenge_id: pending.challenge,
            factor_id: field("factor"), credential: values.get("credential") } : { op: "confirm", command_id: decide, request };
          const body = { request_id: newRequestId("confirm"), scope, input };
          const r = await send("CR-14.assurance.establish.v1", body);
          const expires = typeof r.expires_at === "number" ? r.expires_at * 1000 : Date.parse(r.expires_at);
          if (!(expires > Date.now())) throw Error();
          if (!pending && r.next_action === "PROVE" && valid(r.challenge_id)) {
            setPending({ request, expires, challenge: r.challenge_id });
          } else if (pending && r.next_action === "APPROVE" && r.approval_status === "PENDING" &&
              valid(r.proof_id) && r.proof_id === r.reference_id && valid(r.approval_id)) {
            setPending({ ...pending, expires, proof: r.proof_id, approval: r.approval_id });
          } else throw Error();
        }
      }
    } catch (err) {
      if (signal.aborted) return;
      if (pending && Date.now() >= pending.expires) setPending(undefined);
      fail(isApiError(err) && err.httpStatus === 409
        ? t("Данные устарели. Сверьте версию заявки.", "Check the current case version.")
        : t("Результат не подтверждён. Проверьте данные и права доступа.", "Unconfirmed. Check details and access."));
    } finally {
      active.current = null;
      if (!signal.aborted) wait(false);
    }
  }

  return <details>
    <summary style={{ paddingBlock: 12, cursor: "pointer" }}>{title}</summary>
    <form className="stack-sm" onSubmit={submit} autoComplete="off">
      {start && <p>{t("Используйте данные от службы восстановления. Не вводите пароль или код входа.",
        "Use the details from the recovery provider. Do not enter your password or login code.")}</p>}
      {!pending && (review || start) && <label>{t("Номер заявки", "Case ID")}
        <input name="case" disabled={busy} required maxLength={128} /></label>}
      {start && <label>{t("Идентификатор подтверждения провайдера", "Provider receipt ID")}
        <input name="receipt" disabled={busy} required maxLength={128} /></label>}
      {!review && !start && <label>{t("Идентификатор разрешения из уведомления об одобрении", "Authorization ID from the approval notification")}
        <input name="authorization" disabled={busy} required maxLength={128} /></label>}
      {review && (!pending ? <>
        <label>{t("Текущая версия заявки", "Current case version")}<input name="version" type="number" min={1} max={2} required disabled={busy} /></label>
        <label>{t("Решение", "Decision")}<select name="decision" required defaultValue="" disabled={busy}>
          <option value="" disabled>{t("Выберите решение", "Choose a decision")}</option>
          <option value="APPROVE">{t("Одобрить", "Approve")}</option>
          <option value="REJECT">{t("Отклонить", "Reject")}</option>
        </select></label>
        <label>{t("Код причины", "Reason code")}<input name="reason" required maxLength={128} disabled={busy} /></label>
      </> : <>
        <strong>{pending.request.input.recovery_id} · {pending.request.input.decision === "APPROVE"
          ? t("Одобрить", "Approve") : t("Отклонить", "Reject")} · {pending.request.input.reason_code}</strong>
        {pending.approval ? <p>{t("После независимого подтверждения отправьте решение.", "Submit after independent approval.")}</p> : <>
          <label>{t("Идентификатор фактора", "Factor ID")}<input name="factor" required disabled={busy} /></label>
          <label>{t("Код подтверждения", "Confirmation code")}<input name="credential" type="password" required autoComplete="one-time-code" disabled={busy} /></label>
        </>}
        <button type="button" disabled={busy} onClick={() => { setPending(undefined); fail(""); }}>{t("Отмена", "Cancel")}</button>
      </>)}
      <button type="submit" disabled={busy}>{pending?.approval ? t("Отправить решение", "Submit decision")
        : pending ? t("Подтвердить", "Confirm") : title}</button>
      {message && <p role="status">{message}</p>}
      {error && <p role="alert">{error}</p>}
    </form>
  </details>;
}

export function RecoveryPanel({ ru }: { ru: boolean }) {
  const home = useHome();
  return <section className="card stack-sm" style={{ overflowWrap: "anywhere" }} data-testid="recovery-panel">
    <h2>{ru ? "Восстановление доступа" : "Account recovery"}</h2>
    <p>{ru ? "Если все факторы потеряны, два независимых проверяющих могут разрешить однократную регистрацию нового фактора."
      : "If all factors are lost, two independent reviewers can authorize one-time factor reenrollment."}</p>
    <RecoveryForm ru={ru} action="start" />
    <RecoveryForm ru={ru} action="authorization.read" />
    {home.viewState === "READY" && !home.isOffline && !home.lastError &&
      home.hasPermittedAction("security.recovery.decide") && <RecoveryForm ru={ru} action="decide" />}
  </section>;
}
