import { useEffect, useRef, useState, type FormEvent } from "react";
import { callContract, newIdempotencyKey, newRequestId } from "../api/client";

import { activeFactors } from "../api/personalFactors";

const scope = { kind: "GLOBAL_OWNER" };
const command_id = "CR-16.handle.reissue.review.v1";
type Item = {
  normalized_handle: string; reservation_id: string; generation: number; version: number;
  state: "RESERVED" | "COOLDOWN" | "REISSUE_ELIGIBLE";
  eligible_at: string | null; review_state: "PENDING" | "APPROVED" | "REJECTED";
};
type Page = { view: string; items: Item[]; next_cursor: string | null };
const valid = (v: unknown): v is string => typeof v === "string" && v.length > 0 && v.length <= 128;

export async function releaseOwnHandle(own: Pick<Item, "normalized_handle" | "reservation_id" | "generation" | "version">,
  signal: AbortSignal) {
  const request_id = newRequestId("release");
  const { result, request_id: returned } = await callContract<{
    availability: string; state: string; reservation_generation: number; normalized_handle: string;
    reservation_id: string; version: number; eligible_at: string;
  }>("CR-16.handle.release.v1", {
    scope, request_id, idempotency_key: newIdempotencyKey("release"), expected_version: own.version,
    input: { handle: own.normalized_handle, generation: own.generation },
  }, { mutation: true, signal });
  if (returned !== request_id || result.availability !== "UNAVAILABLE" || result.state !== "COOLDOWN" ||
      result.reservation_generation !== own.generation || result.reservation_id !== own.reservation_id ||
      result.normalized_handle !== own.normalized_handle || result.version !== own.version + 1 ||
      !Number.isFinite(Date.parse(result.eligible_at))) throw Error();
}

type Decision = "APPROVE" | "REJECT";
type Request = {
  scope: typeof scope; request_id: string; idempotency_key: string; expected_version: number;
  input: { reservation_id: string; generation: number; decision: Decision; reason_code: string };
};
type Assurance = {
  intent_id?: string; state?: string; challenge_id?: string; expires_at: string | number; next_action: string; reference_id?: string;
  proof_id?: string; approval_id?: string; approval_status?: string;
};
type Pending = { intent: string; factors: string[]; request: Request; challenge: string; expires: number; proof?: string; approval?: string };

function Review({ project, item, ru, done }: { project: string; item: Item; ru: boolean; done: () => void }) {
  const [pending, setPending] = useState<Pending>();
  const [busy, wait] = useState(false);
  const [error, fail] = useState(false);
  const active = useRef<AbortController | null>(null);
  useEffect(() => () => active.current?.abort(), []);
  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (active.current) return;
    const form = new FormData(event.currentTarget);
    const secret = event.currentTarget.querySelector<HTMLInputElement>('input[type="password"]');
    if (secret) secret.value = "";
    const controller = new AbortController();
    active.current = controller;
    const { signal } = controller;
    wait(true);
    fail(false);
    try {
      if (pending && Date.now() >= pending.expires) throw Error();
      const request = pending?.request ?? {
        request_id: newRequestId("review"), idempotency_key: newIdempotencyKey("review"), scope,
        expected_version: item.version, input: {
          reservation_id: item.reservation_id, generation: item.generation,
          decision: form.get("decision") as Decision, reason_code: String(form.get("reason")).trim(),
        },
      };
      if (pending?.proof && pending.approval) {
        const response = await callContract<Pick<Item, "version" | "reservation_id" | "generation" | "review_state">>(
          command_id, { ...request, security_references: { proof_id: pending.proof, approval_ids: [pending.approval] } },
          { mutation: true, signal });
        if (signal.aborted) return;
        const row = response.result;
        const approved = request.input.decision === "APPROVE";
        if (response.request_id !== request.request_id || row.reservation_id !== item.reservation_id ||
            row.version !== item.version + 1 || row.generation !== item.generation + Number(approved) ||
            row.review_state !== (approved ? "APPROVED" : "REJECTED")) throw Error();
        done();
        return;
      }
      const factors = (await activeFactors(project, signal)).map(f => f.factor_id);
      const factor_id = String(form.get("factor") ?? "");
      if (signal.aborted || !factors.length || (pending && (Date.now() >= pending.expires ||
          !pending.factors.includes(factor_id) || !factors.includes(factor_id)))) throw Error();
      const input = pending ? {
        command_id, request, op: "prove", challenge_id: pending.challenge,
        factor_id, credential: form.get("credential"),
      } : { command_id, request, op: "confirm" };
      const request_id = newRequestId("review-auth");
      const response = await callContract<Assurance>("CR-14.assurance.establish.v1",
        { request_id, scope, input }, { mutation: true, signal });
      if (signal.aborted) return;
      const r = response.result;
      const expires = typeof r.expires_at === "number" ? r.expires_at * 1000 : Date.parse(r.expires_at);
      if (response.request_id !== request_id || !(expires > Date.now())) throw Error();
      if (!pending && r.next_action === "PROVE" && valid(r.challenge_id) && valid(r.intent_id))
        setPending({ request, intent: r.intent_id, factors, expires, challenge: r.challenge_id });
      else if (pending && r.next_action === "APPROVE" && r.approval_status === "PENDING" &&
        r.intent_id === pending.intent && r.state === "ACTIVE" && valid(r.approval_id) && valid(r.proof_id) && r.reference_id === r.proof_id)
        setPending({ ...pending, expires, proof: r.proof_id, approval: r.approval_id });
      else throw Error();
    } catch {
      if (!signal.aborted) {
        if (!pending?.approval || Date.now() >= pending.expires) setPending(undefined);
        fail(true);
      }
    } finally {
      active.current = null;
      if (!signal.aborted) wait(false);
    }
  }
  return <form onSubmit={submit} className="stack-sm">
    {!pending ? <>
      <label>{ru ? "Решение" : "Decision"}
        <select required name="decision" defaultValue="" disabled={busy}>
          <option disabled value="">{ru ? "Выберите решение" : "Choose a decision"}</option>
          <option value="APPROVE">{ru ? "Разрешить повторную выдачу" : "Allow reissue"}</option>
          <option value="REJECT">{ru ? "Отклонить" : "Reject"}</option>
        </select>
      </label>
      <label>{ru ? "Код причины" : "Reason code"}<input name="reason" maxLength={64} required disabled={busy} /></label>
    </> : <>
      <strong>{pending.request.input.decision === "APPROVE" ? (ru ? "Разрешить" : "Approve")
        : (ru ? "Отклонить" : "Reject")} · {pending.request.input.reason_code}</strong>
      {pending.approval ? <>
        <span>{ru ? "ID действия" : "Intent ID"} <code>{pending.intent}</code></span>
        <span>{ru ? "ID запроса" : "Approval ID"} <code>{pending.approval}</code></span>
        <p>{ru ? "Отправьте решение после независимого одобрения." : "Submit after independent approval."}</p></>
        : <>
          <label>{ru ? "Идентификатор фактора" : "Factor ID"}<select required name="factor" disabled={busy} defaultValue="">
            <option value="" disabled>{ru ? "Выберите активный фактор" : "Select an active factor"}</option>
            {pending.factors.map(id => <option key={id} value={id}>{id}</option>)}
          </select></label>
          <label>{ru ? "Код подтверждения" : "Confirmation code"}
            <input name="credential" required type="password" autoComplete="one-time-code" disabled={busy} />
          </label>
        </>}
      <button type="button" disabled={busy} onClick={() => { setPending(undefined); fail(false); }}>{ru ? "Отмена" : "Cancel"}</button>
    </>}
    <button className="self-action" disabled={busy}>{pending?.approval ? (ru ? "Отправить решение" : "Submit decision")
      : (ru ? "Подтвердить решение" : "Confirm decision")}</button>
    {error && <p role="alert">{ru ? "Решение не подтверждено. Проверьте доступ и одобрение. Если независимый проверяющий недоступен, обратитесь в поддержку."
      : "Decision unconfirmed. Check access and approval. If an independent reviewer is unavailable, contact support."}</p>}
  </form>;
}

export function HandleReview({ ru, review = false, project }: { ru: boolean } & (
  { review?: false; project?: never } | { review: true; project: string }
)) {
  const view = review ? "REVIEW_QUEUE" : "OWN_STATUS";
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState<{ cursor?: string }>({});
  const [page, setPage] = useState<Page | null>();
  const [saved, setSaved] = useState(false);
  useEffect(() => {
    if (!open) return;
    setPage(undefined);
    const controller = new AbortController();
    const { signal } = controller;
    const request_id = newRequestId("handle-list");
    callContract<Page>("CR-16.handle.availability.v1", { request_id, scope, input: { view, page: { limit: 10, ...query } } },
      { mutation: false, signal }).then(response => {
        if (signal.aborted) return;
        const p = response.result;
        if (response.request_id !== request_id || p.view !== view || !Array.isArray(p.items) ||
            (p.next_cursor !== null && !valid(p.next_cursor)) || p.items.some(h =>
              !valid(h.reservation_id) || !/^[a-z][a-z0-9_]{2,23}$/.test(h.normalized_handle) ||
              !Number.isSafeInteger(h.version) || h.version < 1 || !Number.isSafeInteger(h.generation) || h.generation < 1 ||
              !["COOLDOWN", "RESERVED", "REISSUE_ELIGIBLE"].includes(h.state) ||
              !["APPROVED", "REJECTED", "PENDING"].includes(h.review_state) ||
              (h.state !== "RESERVED" && !Number.isFinite(Date.parse(h.eligible_at ?? ""))) ||
              (review && (h.state !== "COOLDOWN" || h.review_state !== "PENDING")))) throw Error();
        setPage(p);
      }).catch(() => { if (!signal.aborted) setPage(null); });
    return () => controller.abort();
  }, [open, view, query]);
  return <details className="card" onToggle={event => { setOpen(event.currentTarget.open); setSaved(false); }}>
    <summary>{review ? (ru ? "Рассмотреть повторную выдачу имён" : "Review username reissues")
      : (ru ? "Состояние моих имён" : "My username status")}</summary>
    {saved && <p role="status">{ru ? "Решение сохранено." : "Decision saved."}</p>}
    {open && <div className="stack-sm">
      {page === undefined ? (ru ? "Загрузка…" : "Loading…") : !page ? (review
          ? (ru ? "Сервер не подтвердил доступ к очереди. Обновите список. Если рассмотрение по-прежнему недоступно, обратитесь в поддержку."
            : "Queue access unconfirmed. Refresh the list. If review is still unavailable, contact support.")
          : (ru ? "Список недоступен." : "List unavailable."))
        : !page.items.length ? (ru ? "Список пуст." : "No entries.") : page.items.map(h =>
          <article key={h.reservation_id + "/" + h.version} className="stack-sm">
            <strong>@{h.normalized_handle}</strong>
            {h.state === "RESERVED" ? (ru ? "Занято вами" : "Reserved by you") : <>
              <span>{ru ? "Повторная выдача возможна после одобрения и не ранее " : "Reissue requires approval and is possible from "}
                {new Date(h.eligible_at!).toLocaleString(ru ? "ru" : "en")}</span>
              {h.review_state === "REJECTED" ? (ru ? "Отклонено" : "Rejected") :
                h.review_state === "APPROVED" ? (ru ? "Повторная выдача разрешена" : "Eligible for reissue")
                : (ru ? "Ожидает решения" : "Awaiting decision")}
              {review && project && <Review project={project} item={h} ru={ru} done={() => { setSaved(true); setQuery({}); }} />}
            </>}
          </article>)}
      {page?.next_cursor && <button onClick={() => setQuery({ cursor: page.next_cursor! })}>{ru ? "Далее" : "Next"}</button>}
      <button disabled={page === undefined} onClick={() => { setQuery({}); setSaved(false); }}>{ru ? "Обновить список" : "Refresh list"}</button>
    </div>}
  </details>;
}

// No credential collection, device enrollment or review grant on this path.
export function ProfileConfirmation({ project, ru, canReview, onSettings }: {
  project: string; ru: boolean; canReview: boolean; onSettings?: () => void;
}) {
  const t = (r: string, e: string) => ru ? r : e;
  const [count, setCount] = useState<number | null>();
  const [busy, setBusy] = useState(false);
  const active = useRef<AbortController | null>(null);
  useEffect(() => () => active.current?.abort(), []);
  async function check() {
    if (active.current) return;
    const controller = new AbortController();
    active.current = controller;
    setBusy(true);
    setCount(undefined);
    try {
      const rows = await activeFactors(project, controller.signal);
      if (!controller.signal.aborted) setCount(rows.length);
    } catch {
      if (!controller.signal.aborted) setCount(null);
    } finally {
      active.current = null;
      if (!controller.signal.aborted) setBusy(false);
    }
  }
  return <section className="card stack-sm" data-testid="profile-confirmation">
    <h2>{t("Подтверждение чувствительных действий", "Sensitive action verification")}</h2>
    <button type="button" className="btn-secondary" disabled={busy} onClick={() => void check()}>
      {t("Проверить доступные факторы", "Check available factors")}
    </button>
    <p role="status">{busy ? t("Проверяем…", "Checking…") : count === null
      ? t("Список факторов недоступен. Проверьте доступ к проекту.", "Cannot load factors. Check project access.")
      : count === 0 ? t("Нет активного фактора. Обратитесь в поддержку за допуском для первого фактора или помощью с восстановлением доступа.",
        "No active factor. Contact support for first-factor authorization or help recovering access.")
      : count === undefined ? t("Для подтверждения нужен ранее подключённый фактор.", "An existing factor is required.")
      : t("Активных факторов — ", "Active factors — ") + count +
        t(". Действие нужно подтвердить отдельно.", ". Confirm each action separately.")}</p>
    {!!count && onSettings && <button type="button" className="btn-secondary" onClick={onSettings}>
      {t("Открыть настройки для управления факторами", "Open settings to manage factors")}
    </button>}
    {!canReview && !!count && <p>{t("В этом проекте вам недоступно рассмотрение повторной выдачи имён. Если нужен доступ, обратитесь в поддержку.",
      "You cannot review username reissues in this project. Contact support if you need access.")}</p>}
    {canReview && !!count && <HandleReview review project={project} ru={ru} />}
  </section>;
}
