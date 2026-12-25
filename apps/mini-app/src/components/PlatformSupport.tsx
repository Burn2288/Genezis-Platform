import { useEffect, useRef, useState } from "react";
import { assignSupportTicket, replySupportTicket } from "../api/portal";
import { callContract, isApiError, newIdempotencyKey, newRequestId } from "../api/client";

type Props = { subjectId: string; locale: "ru" | "en" };
type Labels = Record<string, [string, string]>;
const kinds: Labels = {
  GENERAL: ["Вопрос", "Question"], COMPLAINT: ["Жалоба", "Complaint"], APPEAL: ["Апелляция", "Appeal"],
};
const states: Labels = {
  OPEN: ["Открыто", "Open"], ASSIGNED: ["В работе", "Assigned"], ESCALATED: ["Передано", "Escalated"],
  CLOSED: ["Закрыто", "Closed"], REOPENED: ["Открыто повторно", "Reopened"],
};
const assignments: Labels = {
  MINE: ["Назначено мне", "Assigned to me"], ASSIGNED: ["Назначено", "Assigned"],
  UNASSIGNED: ["Без ответственного", "Unassigned"],
};
type Ticket = {
  tenant_id: string; ticket_id: string; project: string; title: string;
  kind: string; state: string; assignment: string; created: number; updated: number;
};
type Card = Ticket & {
  version: number; assignees: string[]; can_reply: boolean;
  messages: {body: string; customer: boolean}[];
  body: string; resolution: string | null };
type Page = { items: Ticket[]; total: number; offset: number; limit: number };
type Filters = { q: string; kind?: string; state?: string; assignment?: string };
type Query = { filters: Filters; offset: number; ticket?: Ticket };
type Result = { subject_id: string } & (Page | { card: Card });
const field = { width: "100%", minWidth: 0, minHeight: 44, font: "inherit", boxSizing: "border-box" } as const;

function valid(t: Ticket) {
  return t && [t.ticket_id, t.tenant_id, t.project, t.title].every(x => typeof x === "string" && x.trim()) &&
    Object.hasOwn(kinds, t.kind) && Object.hasOwn(states, t.state) && Object.hasOwn(assignments, t.assignment) &&
    Number.isSafeInteger(t.created) && Number.isSafeInteger(t.updated);
}

// Render only with the server's current support_available hint. It does not
// authorize any read. Every navigation rechecks access on the server.
export function PlatformSupport(props: Props) {
  const [open, setOpen] = useState(false);
  return <>
    <button className="at-link" type="button" aria-expanded={open} onClick={() => setOpen(!open)}>
      {props.locale === "ru" ? "Обращения клиентов" : "Customer tickets"}
      <span aria-hidden="true">{open ? "−" : "+"}</span>
    </button>
    {open && <Queue key={props.subjectId} {...props} />}
  </>;
}

function Queue({ subjectId, locale }: Props) {
  const ru = locale === "ru";
  const [draft, setDraft] = useState<Filters>({ q: "" });
  const [query, setQuery] = useState<Query>({ filters: draft, offset: 0 });
  const [result, setResult] = useState<Result | "denied" | "failed" | null>(null);
  const [reply, setReply] = useState("");
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);
  const pending = useRef<AbortController | null>(null);
  useEffect(() => () => pending.current?.abort(), []);
  const navigate = (next: Query) => {
    if (!next.ticket) setReply("");
    setNotice("");
    setResult(null);
    setQuery(next);
  };
  useEffect(() => {
    const controller = new AbortController();
    const { ticket, offset, filters } = query;
    const input = ticket
      ? { view: "CARD", tenant_id: ticket.tenant_id, ticket_id: ticket.ticket_id }
      : { view: "QUEUE", ...filters, offset };
    void callContract<Result>("FT.platform.admin.v1", {
      operation: "support", request_id: newRequestId("support"), input,
    }, { mutation: true, signal: controller.signal }).then(({ result: data }) => {
      if (controller.signal.aborted) return;
      if (data.subject_id !== subjectId) throw new Error();
      if (ticket) {
        if (!("card" in data) || !valid(data.card) ||
            !Number.isSafeInteger(data.card.version) || data.card.version < 1 ||
            !Array.isArray(data.card.assignees) || !data.card.assignees.every(id => typeof id === "string" && id.trim()) ||
            !Array.isArray(data.card.messages) || !data.card.messages.every(m =>
              typeof m.body === "string" && typeof m.customer === "boolean") || data.card.tenant_id !== ticket.tenant_id ||
            data.card.ticket_id !== ticket.ticket_id || typeof data.card.body !== "string" ||
            !(data.card.resolution === null || typeof data.card.resolution === "string")) throw new Error();
      } else if (!("items" in data) || !Array.isArray(data.items) || !data.items.every(valid) ||
          data.offset !== offset || !Number.isSafeInteger(data.total) || data.total < 0 ||
          !Number.isSafeInteger(data.limit) || data.limit < 1 || data.items.length > data.limit ||
          data.items.length !== Math.max(0, Math.min(data.limit, data.total - offset))) throw new Error();
      setResult(data);
    }).catch(error => {
      if (controller.signal.aborted) return;
      setReply("");
      setNotice("");
      setResult(isApiError(error) && [401, 403, 404].includes(error.httpStatus ?? 0) ? "denied" : "failed");
    });
    return () => controller.abort();
  }, [query, subjectId]);

  function select(key: "kind" | "state" | "assignment", labels: Labels, title: string) {
    return <select aria-label={title} style={field} value={draft[key] ?? ""}
      onChange={e => setDraft({...draft, [key]: e.target.value || undefined})}>
      <option value="">{title}</option>
      {Object.entries(labels).map(([id, names]) => <option key={id} value={id}>{names[ru ? 0 : 1]}</option>)}
    </select>;
  }
  const date = (seconds: number) => new Date(seconds * 1000).toLocaleString(locale, {
    dateStyle: "short", timeStyle: "short",
  });
  function details(t: Ticket) {
    const i = ru ? 0 : 1;
    return <>
      <strong>{t.title}</strong>
      <span>{t.project} · {kinds[t.kind][i]}</span>
      <span>{states[t.state][i]} · {assignments[t.assignment][i]}</span>
      <small>{ru ? "Обновлено" : "Updated"} · {date(t.updated)}</small>
    </>;
  }
  const page = result && typeof result === "object" && "items" in result ? result : null;
  const card = result && typeof result === "object" && "card" in result ? result.card : null;
  async function save(t: Card, staff?: string) {
    if (pending.current || (staff !== undefined ? !t.assignees.includes(staff)
      : t.can_reply !== true || !reply.trim())) return;
    const controller = new AbortController();
    pending.current = controller;
    const meta = {ticketId:t.ticket_id, expectedVersion:t.version, signal:controller.signal,
      idempotencyKey:newIdempotencyKey("idem-support")};
    setBusy(true);
    setNotice("");
    try {
      const body = reply.trim();
      const result = staff !== undefined
        ? (await assignSupportTicket(t.tenant_id, {...meta, assigneeId:staff, reasonCode:"TRIAGE_ASSIGNED"})).result
        : (await replySupportTicket(t.tenant_id, {...meta, body, visibility:"PUBLIC"})).result;
      if (controller.signal.aborted) return;
      const saved = result.ticket;
      if (saved.ticket_id !== t.ticket_id || saved.tenant_id !== t.tenant_id || saved.version !== t.version + 1 ||
          (staff !== undefined ? saved.assignee_id !== staff || saved.state !== "ASSIGNED"
            : saved.state !== t.state || !("message_id" in result) || !result.message_id ||
              !saved.messages.some(m => m.message_id === result.message_id && m.visibility === "PUBLIC" &&
                m.author_subject_id === subjectId && m.body === body))) throw new Error();
      if (staff === undefined) setReply("");
      navigate({...query});
      setNotice(staff !== undefined ? (ru ? "Назначение сохранено" : "Assignment saved")
        : (ru ? "Ответ отправлен" : "Reply sent"));
    } catch (error) {
      if (controller.signal.aborted) return;
      if (isApiError(error) && [401,403,404].includes(error.httpStatus ?? 0)) {
        setReply("");
        setResult("denied");
        return;
      }
      navigate({...query});
      setNotice(ru ? "Изменение не подтверждено. Проверьте карточку перед повтором."
        : "Change unconfirmed. Review the ticket before retrying.");
    } finally {
      pending.current = null;
      if (!controller.signal.aborted) setBusy(false);
    }
  }
  return <section className="at-box" style={{minWidth:0, overflowWrap:"anywhere", display:"grid", gap:12}}>
    <h2>{query.ticket ? (ru ? "Карточка обращения" : "Ticket details") : (ru ? "Общая очередь" : "Support queue")}</h2>
    {query.ticket ? <button type="button" className="at-link"
      disabled={busy} onClick={() => navigate({...query, ticket:undefined})}>{ru ? "К очереди" : "Back to queue"}</button>
      : <form style={{display:"grid", gap:8, minWidth:0}} onSubmit={e => {
        e.preventDefault(); navigate({filters:draft, offset:0});
      }}>
        <label>{ru ? "Тема, номер или код проекта" : "Subject, ticket or project ID"}
          <input style={field} type="search" value={draft.q} maxLength={128}
            onChange={e => setDraft({...draft, q:e.target.value})} />
        </label>
        {select("kind", kinds, ru ? "Все категории" : "All categories")}
        {select("state", states, ru ? "Все статусы" : "All states")}
        {select("assignment", assignments, ru ? "Все назначения" : "All assignments")}
        <button className="at-link">{ru ? "Показать" : "Apply"}</button>
        <button type="button" className="at-link" onClick={() => {
          const filters = { q: "" }; setDraft(filters); navigate({filters, offset:0});
        }}>{ru ? "Сбросить фильтры" : "Clear filters"}</button>
      </form>}
    {!result && <p role="status">{ru ? "Загрузка…" : "Loading…"}</p>}
    {typeof result === "string" && <p role="alert">{result === "denied"
      ? (ru ? "Доступ к данным не подтверждён" : "Access not confirmed")
      : (ru ? "Не удалось загрузить данные" : "Unable to load data")}</p>}
    {result && <button type="button" className="at-link" disabled={busy} onClick={() => navigate({...query})}>
      {ru ? "Обновить" : "Refresh"}</button>}
    {page && <>
      <p role="status">{ru ? "Найдено" : "Results"} · {page.total}</p>
      {page.items.map(t => <button key={t.ticket_id} type="button" className="at-link"
        style={{display:"grid", gap:4, textAlign:"left", whiteSpace:"normal", minWidth:0, overflowWrap:"anywhere"}}
        onClick={() => navigate({...query,ticket:t})}>{details(t)}</button>)}
      {page.offset > 0 && <button type="button" className="at-link"
        onClick={() => navigate({...query,offset:Math.max(0,page.offset-page.limit)})}>{ru ? "Назад" : "Previous"}</button>}
      {page.offset+page.limit < page.total && <button type="button" className="at-link"
        onClick={() => navigate({...query,offset:page.offset+page.limit})}>{ru ? "Далее" : "Next"}</button>}
    </>}
    {card && <article style={{display:"grid", gap:6, minWidth:0}}>
      {notice && <p role="status">{notice}</p>}
      {details(card)}
      <small>№ {card.ticket_id} · {ru ? "Создано" : "Created"} · {date(card.created)}</small>
      <p style={{whiteSpace:"pre-wrap"}}>{card.body}</p>
      {card.messages.map((m,i) => <p key={i} style={{whiteSpace:"pre-wrap"}}>
        <strong>{m.customer ? (ru ? "Клиент" : "Customer") : (ru ? "Поддержка" : "Support")}</strong>
        <br/>{m.body}</p>)}
      {card.assignees.length > 0 && <form onSubmit={e => {
        e.preventDefault();
        void save(card, String(new FormData(e.currentTarget).get("staff")));
      }}>
        <select style={field} required disabled={busy} defaultValue="" name="staff"
          aria-label={ru ? "Сотрудник" : "Staff"}>
          <option value="" disabled>{ru ? "Выберите сотрудника" : "Choose staff"}</option>
          {card.assignees.map(id => <option key={id} value={id}>{id}</option>)}
        </select>
        <button className="at-link" disabled={busy}>{card.assignment === "UNASSIGNED"
          ? (ru ? "Назначить" : "Assign") : (ru ? "Переназначить" : "Reassign")}</button>
      </form>}
      {card.can_reply === true && <form onSubmit={e => {e.preventDefault(); void save(card);}}>
        <label>{ru ? "Ответ клиенту" : "Public reply"}
          <textarea style={field} rows={4} maxLength={2048} disabled={busy}
            value={reply} onChange={e => setReply(e.target.value)}/>
        </label>
        <button className="at-link" disabled={busy || !reply.trim()}>{ru ? "Отправить ответ" : "Send reply"}</button>
      </form>}
      {card.resolution && <p>{ru ? "Итог" : "Outcome"} · {card.resolution}</p>}
    </article>}
  </section>;
}
