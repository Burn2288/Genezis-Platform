import "./S4R6.css";
import "./SupportR5.css";
import "./Support61.css";
import "./Queue51.css";
import { ReplyField } from "./ReplyField";
import { R3Title } from "./R3";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { escalateSupportTicket, assignSupportTicket, closeSupportTicket, reopenSupportTicket, replySupportTicket } from "../api/portal";
import { callContract, isApiError, newIdempotencyKey, newRequestId } from "../api/client";

type Props = { initial?: Pick<Ticket, "ticket_id" | "tenant_id">; back?: () => void; subjectId: string; locale: "ru" | "en" };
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
type Action = "escalate" | "assign" | "reply" | "note" | "close" | "reopen";
const empty = {reply:"", note:"", close:"", reopen:""};
type Hours = {
  policy_version: number; window_state: "OPEN" | "CLOSED"; days: number;
  start: string; end: string; time_zone: string; next_window_start: number | null; checked_at: number;
};
type Card = Ticket & {
  hours?: Hours | null;
  escalation_target?: string; escalated_queue_id?: string;
  notes?: string[]; can_note: boolean; can_close: boolean; can_reopen: boolean;
  version: number; assignees: string[]; can_reply: boolean;
  messages: {body: string; customer: boolean; created?: number}[];
  diagnostics?: {operation_id: string; visibility: string; created: number}[];
  body: string; resolution: string | null };
type Page = { items: Ticket[]; total: number; offset: number; limit: number };
type Filters = { q: string; kind?: string; state?: string; assignment?: string };
type Query = { filters: Filters; offset: number; ticket?: Pick<Ticket, "ticket_id" | "tenant_id"> };
type Result = { subject_id: string } & (Page | { card: Card });
const field = { width: "100%", minWidth: 0, minHeight: 44, font: "inherit", boxSizing: "border-box" } as const;

function ProjectHours({hours:h, ru}: {hours:Card["hours"]; ru:boolean}) {
  const clock = /^(?:[01]\d|2[0-3]):[0-5]\d$/;
  const timestamp = (n: unknown): n is number =>
    typeof n === "number" && Number.isSafeInteger(n) && n > 0 && n < 253402300800;
  const utc = (seconds:number) => new Date(seconds * 1000).toLocaleString(ru ? "ru" : "en",
    {dateStyle:"medium", timeStyle:"short", timeZone:"UTC"}) + " UTC";
  const days = ru ? ["Пн","Вт","Ср","Чт","Пт","Сб","Вс"] : ["Mon","Tue","Wed","Thu","Fri","Sat","Sun"];
  const confirmed = h && Number.isSafeInteger(h.policy_version) && h.policy_version > 0 &&
    Number.isInteger(h.days) && h.days > 0 && h.days < 128 &&
    clock.test(h.start) && clock.test(h.end) && h.start < h.end &&
    /^UTC[+-]\d{2}:(00|15|30|45)$/.test(h.time_zone) && timestamp(h.checked_at) &&
    ((h.window_state === "OPEN" && h.next_window_start === null) ||
     (h.window_state === "CLOSED" && timestamp(h.next_window_start) && h.next_window_start > h.checked_at));
  return <section>
    <h3>{ru ? "Часы поддержки проекта" : "Project support hours"}</h3>
    {confirmed ? <>
      <p>{days.filter((_,i) => h.days & (1 << i)).join(", ")} · {h.start}–{h.end} · {h.time_zone}</p>
      <small>{h.window_state === "OPEN" ? (ru ? "В рабочее время" : "Within scheduled hours")
        : (ru ? "Вне рабочего времени" : "Outside scheduled hours")} · {utc(h.checked_at)}</small>
      {h.next_window_start !== null && <p>{ru ? "Следующее окно" : "Next window"} · {utc(h.next_window_start)}</p>}
    </> : <p>{ru ? "Часы поддержки уточняются" : "Support hours are being confirmed"}</p>}
  </section>;
}

function valid(t: Ticket) {
  return t && [t.ticket_id, t.tenant_id, t.project, t.title].every(x => typeof x === "string" && x.trim()) &&
    Object.hasOwn(kinds, t.kind) && Object.hasOwn(states, t.state) && Object.hasOwn(assignments, t.assignment) &&
    Number.isSafeInteger(t.created) && Number.isSafeInteger(t.updated);
}

// Render only with the server's current support_available hint. It does not
// authorize any read. Every navigation rechecks access on the server.
export function PlatformSupport(props: Props) {
  const [open, setOpen] = useState(false);
  if (props.back) return <Queue key={props.subjectId} {...props} />;
  return <>
    <button className="at-link" type="button" aria-expanded={open} onClick={() => setOpen(!open)}>
      {props.locale === "ru" ? "Обращения клиентов" : "Customer tickets"}
      <span aria-hidden="true">{open ? "−" : "+"}</span>
    </button>
    {open && <Queue key={props.subjectId} {...props} />}
  </>;
}

function Queue({ subjectId, locale, back, initial }: Props) {
  const ru = locale === "ru";
  const [expanded, expand] = useState(false);
  const position = useRef<{y:number; key:string} | undefined>(undefined);
  const list = useRef<HTMLElement>(null);
  const [draft, setDraft] = useState<Filters>({ q: "" });
  const [query, setQuery] = useState<Query>({ filters: draft, offset: 0, ticket: initial });
  const [result, setResult] = useState<Result | "denied" | "failed" | null>(null);
  const [texts, setTexts] = useState(empty);
  const [actionMode, choose] = useState<Action>();
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);
  const pending = useRef<AbortController | null>(null);
  useEffect(() => () => pending.current?.abort(), []);
  const navigate = (next: Query) => {
    if (!next.ticket) setTexts(empty);
    choose(undefined);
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
            (data.card.notes !== undefined && (!Array.isArray(data.card.notes) ||
              !data.card.notes.every(n => typeof n === "string"))) ||
            (data.card.diagnostics !== undefined && !Array.isArray(data.card.diagnostics)) ||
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
      setTexts(empty);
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
    const owner = t.assignment === "UNASSIGNED" ? (ru ? "Не назначен" : "Unassigned")
      : t.assignment === "MINE" ? (ru ? "На мне" : "Mine") : (ru ? "Назначен" : "Assigned");
    const updated = date(t.updated);
    return <>
      <span className="r51-title">{t.title}</span>
      <span className="r51-meta">{t.project} · {kinds[t.kind][i]}</span>
      <span className="r51-meta queue51-info">
        <span className="r51-chip" data-state={t.state}>{!ru && t.state === "ASSIGNED" ? "In progress" : states[t.state][i]}</span>
        <span>{owner}</span>
        <time aria-label={(ru ? "Обновлено " : "Updated ") + updated}>{updated}</time>
      </span>
    </>;
  }
  const page = result && typeof result === "object" && "items" in result ? result : null;
  const card = result && typeof result === "object" && "card" in result ? result.card : null;
  function canEscalate(t: Card) {
    return t.escalation_target === "ESCALATED" && !t.escalated_queue_id &&
      ["OPEN","REOPENED","ASSIGNED"].includes(t.state);
  }
  async function save(t: Card, action: Action, value = "") {
    const body = action === "assign" || action === "escalate" ? "" : texts[action].trim();
    if (pending.current || (action === "assign" ? !t.assignees.includes(value)
      : action === "escalate" ? !canEscalate(t) || !["COMPLEX_PERMISSION_CHECK", "TIER2_ESCALATION"].includes(value)
      : t[`can_${action}` as const] !== true || !body)) return;
    const controller = new AbortController();
    pending.current = controller;
    const meta = {ticketId:t.ticket_id, expectedVersion:t.version, signal:controller.signal,
      idempotencyKey:newIdempotencyKey("idem-support")};
    setBusy(true);
    setNotice("");
    try {
      const visibility = action === "note" ? "INTERNAL" : "PUBLIC";
      const result = action === "assign"
        ? (await assignSupportTicket(t.tenant_id, {...meta, assigneeId:value, reasonCode:"TRIAGE_ASSIGNED"})).result
        : action === "escalate" ? (await escalateSupportTicket(t.tenant_id, {
          ...meta, targetQueueId:"ESCALATED", reasonCode:value,
        })).result
        : action === "close" ? (await closeSupportTicket(t.tenant_id, {...meta, resolutionNote:body})).result
        : action === "reopen" ? (await reopenSupportTicket(t.tenant_id, {...meta, body})).result
        : (await replySupportTicket(t.tenant_id, {...meta, body, visibility})).result;
      if (controller.signal.aborted) return;
      const saved = result.ticket;
      if (saved.ticket_id !== t.ticket_id || saved.tenant_id !== t.tenant_id ||
          saved.version !== t.version + 1) throw new Error();
      switch (action) {
        case "assign":
          if (saved.assignee_id !== value || saved.state !== "ASSIGNED") throw new Error();
          break;
        case "escalate":
          if (saved.state !== "OPEN" || saved.assignee_id !== null ||
              saved.escalated_queue_id !== t.escalation_target) throw new Error();
          break;
        case "close":
          if (saved.state !== "CLOSED" || saved.resolution_note !== body) throw new Error();
          break;
        case "reopen": {
          const last = saved.messages.at(-1);
          if (saved.state !== "OPEN" || saved.assignee_id !== null || saved.resolution_note !== null ||
              last?.visibility !== "PUBLIC" || last.author_subject_id !== subjectId || last.body !== body ||
              (t.resolution && !saved.messages.slice(0,-1).some(m =>
                m.visibility === "PUBLIC" && m.body === t.resolution))) throw new Error();
          break;
        }
        default:
          if (saved.state !== t.state || !("message_id" in result) || !result.message_id ||
              !saved.messages.some(m => m.message_id === result.message_id && m.visibility === visibility &&
                m.author_subject_id === subjectId && m.body === body)) throw new Error();
      }
      if (action !== "assign" && action !== "escalate") setTexts(prev => ({...prev,[action]:""}));
      navigate({...query});
      setNotice({
        escalate:ru ? "Обращение передано на вторую линию" : "Ticket transferred to second-line support",
        assign:ru ? "Назначение сохранено" : "Assignment saved",
        reply:ru ? "Ответ отправлен" : "Reply sent",
        note:ru ? "Заметка сохранена" : "Note saved",
        close:ru ? "Обращение закрыто" : "Ticket closed",
        reopen:ru ? "Обращение открыто повторно" : "Ticket reopened",
      }[action]);
    } catch (error) {
      if (controller.signal.aborted) return;
      if (isApiError(error) && [401,403,404].includes(error.httpStatus ?? 0)) {
        setTexts(empty);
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
  // The queue is fetched again on return, after local navigation restores the header.
  useLayoutEffect(() => {
    if (!page || !position.current) return;
    const {key,y} = position.current;
    position.current = undefined;
    Array.from(list.current?.querySelectorAll<HTMLButtonElement>("[data-ticket]") ?? [])
      .find(el => el.dataset.ticket === key)?.focus({preventScroll:true});
    window.scrollTo({top:y,behavior:"instant"});
  }, [page]);
  function message(customer: boolean, body: string, created?: number, key?: number) {
    return <div key={key} data-message={customer ? "customer" : "staff"}>
      <div className="s461-byline">
        <strong>{customer ? (ru ? "Клиент" : "Customer") : (ru ? "Поддержка" : "Support")}</strong>
        {typeof created === "number" && Number.isSafeInteger(created) && created > 0 &&
          <time>{date(created)}</time>}
      </div>
      <p style={{whiteSpace:"pre-wrap"}}>{body}</p>
    </div>;
  }
  const customer = ru ? "Автор обращения" : "Ticket author";
  const count = [query.filters.kind,query.filters.state,query.filters.assignment].filter(Boolean).length;
  const search = ru ? "Тема, номер или код проекта" : "Subject, ticket or project ID";
  const title = actionMode ? {
    assign: ru ? "Сотрудники" : "Staff",
    note: ru ? "Заметка" : "Note",
    reply: ru ? "Ответ" : "Reply",
    close: ru ? "Закрытие" : "Close ticket",
    reopen: ru ? "Повторное открытие" : "Reopen ticket",
    escalate: ru ? "Передача" : "Transfer",
  }[actionMode]
    : query.ticket ? (ru ? "Обращение" : "Ticket") : (ru ? "Поддержка" : "Support");
  return <section ref={list} className={query.ticket ? "r4-section r5-support" : "r4-section r5-support r51 queue51"} data-r4-level={actionMode ?? (query.ticket ? "ticket" : "queue")}>
    <div className="r5-heading">
      {(actionMode || query.ticket || back) && <button data-r4-back className="r4-back" type="button" disabled={busy}
        onClick={() => {
          if (actionMode) choose(undefined);
          else if (query.ticket && !(initial && back)) navigate({...query,ticket:undefined});
          else back?.();
        }}>{ru ? "← Назад" : "← Back"}</button>}
      <R3Title title={title} help={ru ? "Клиент видит ответы. Внутренние заметки доступны только команде." : "Customers see replies. Internal notes are for the team only."} />
    </div>
    {!query.ticket && <form className="r5-search" role="search" onSubmit={e => {
      e.preventDefault();
      expand(false);
      navigate({filters:draft,offset:0});
    }}>
      <input style={field} type="search" aria-label={search} placeholder={search} value={draft.q} maxLength={128}
        onChange={e => setDraft({...draft,q:e.target.value})}/>
      <button className="r4-primary">{ru ? "Найти" : "Search"}</button>
      <button className="r4-secondary" type="button" aria-expanded={expanded}
        onClick={() => {
          if (expanded) setDraft({...query.filters,q:draft.q});
          expand(!expanded);
        }}>{ru ? "Фильтры" : "Filters"} · {count}</button>
      {page && <small role="status">{ru ? "Найдено" : "Results"} · {page.total}</small>}
      {expanded && <div className="r5-conditions">
        {select("kind", kinds, ru ? "Все категории" : "All categories")}
        {select("state", states, ru ? "Все статусы" : "All states")}
        {select("assignment", assignments, ru ? "Все назначения" : "All assignments")}
        <button className="r4-primary">{ru ? "Применить" : "Apply"}</button>
        <button type="button" className="r4-secondary" onClick={() => {
          const filters = {q:""}; setDraft(filters); expand(false); navigate({filters,offset:0});
        }}>{ru ? "Сбросить фильтры" : "Clear filters"}</button>
      </div>}
    </form>}
    {!result && <p role="status">{ru ? "Загрузка…" : "Loading…"}</p>}
    {typeof result === "string" && <p role="alert">{result === "denied"
      ? (ru ? "Доступ к данным не подтверждён" : "Access not confirmed")
      : (ru ? "Не удалось загрузить данные" : "Unable to load data")}</p>}
    {page && <>
      {page.total === 0 && <p role="status">{count || query.filters.q.trim()
        ? (ru ? "Нет обращений по этим условиям" : "No matching tickets")
        : (ru ? "Обращений пока нет" : "No tickets yet")}</p>}
      {page.items.length > 0 && <div className="r51-list">
        {page.items.map(t => {
          const key = JSON.stringify([t.tenant_id,t.ticket_id]);
          return <button key={key} data-ticket={key} type="button" className="r51-row"
            onClick={() => {
              position.current = {key,y:window.scrollY};
              navigate({...query,ticket:t});
            }}>{details(t)}</button>;
        })}
      </div>}
      {page.offset > 0 && <button type="button" className="at-link"
        onClick={() => navigate({...query,offset:Math.max(0,page.offset-page.limit)})}>{ru ? "Назад" : "Previous"}</button>}
      {page.offset+page.limit < page.total && <button type="button" className="at-link"
        onClick={() => navigate({...query,offset:page.offset+page.limit})}>{ru ? "Далее" : "Next"}</button>}
    </>}
    {card && <article data-s4r6="" className="r6-stack s4r6-thread">
      {notice && <p role="status">{notice}</p>}
      <section className="r6-panel s4r6-head">
        <h2>{card.title}</h2>
        <small>{ru ? "Обращение" : "Ticket"} № {card.ticket_id}</small>
        <small>{ru ? "Автор · имя недоступно" : "Author · name unavailable"}</small>
        <span>{card.project} · {kinds[card.kind][ru ? 0 : 1]}</span>
        <span>{ru ? "Статус" : "Status"} · {states[card.state][ru ? 0 : 1]}</span>
        <span>{card.assignment === "UNASSIGNED"
          ? (ru ? "Не назначен" : "Unassigned")
          : assignments[card.assignment][ru ? 0 : 1]}</span>
      </section>
      {!actionMode && <>
      <h3>{ru ? "История переписки" : "Conversation history"}</h3>
      {message(true, card.body, card.created)}
      {card.messages.map((m,i) => message(m.customer, m.body, m.created, i))}
      {card.resolution && <p data-message="event">{ru ? "Итог" : "Outcome"} · {card.resolution}</p>}
      {!!card.notes?.length && <section data-message="note" className="s2-note">
        <h3>{ru ? "Внутренние заметки · только команде" : "Internal notes · team only"}</h3>
        {card.notes.map((n,i) => <p key={i} style={{whiteSpace:"pre-wrap"}}>{n}</p>)}
      </section>}
      {card.escalated_queue_id === "ESCALATED" &&
        <p>{ru ? "Вторая линия проекта" : "Project second-line support"}</p>}
      {card.can_reply === true && <button type="button" className="r4-primary r6-primary" disabled={busy}
        onClick={() => { setNotice(""); choose("reply"); }}>{ru ? "Ответить" : "Reply"}</button>}
      {(card.assignees.length > 0 || canEscalate(card) || card.can_note === true ||
        card.can_close === true || card.can_reopen === true) && <details className="s4r6-tools">
        <summary>{ru ? "Действия с обращением" : "Ticket actions"}</summary>
        <div className="r6-actions">
        {(["assign","note","escalate","close","reopen"] as const).map(action => {
          if (action === "assign" ? !card.assignees.length : action === "escalate" ? !canEscalate(card) : card[`can_${action}`] !== true) return null;
          const label = {
            assign: ru ? "Назначить сотрудника" : "Assign staff",
            note: ru ? "Заметка команде" : "Internal note",
            escalate: ru ? "Передать" : "Escalate",
            close: ru ? "Закрыть обращение" : "Close ticket",
            reopen: ru ? "Открыть повторно" : "Reopen",
          }[action];
          return <button className={action === "close" ? "r4-danger" : action === "note" ? "s2-internal" : "r4-secondary"} type="button" key={action} disabled={busy} aria-pressed={actionMode === action}
            onClick={() => { setNotice(""); choose(action); }}>{label}</button>;
        })}
      </div></details>}
      <details className="s2-box">
        <summary>{ru ? "График и диагностика" : "Schedule and diagnostics"}</summary>
        <ProjectHours hours={card.hours} ru={ru}/>
      {card.diagnostics?.filter(d => d?.visibility === "OP_REDACTED" &&
        typeof d.operation_id === "string" && d.operation_id.trim() &&
        Number.isSafeInteger(d.created) && d.created > 0).map(d =>
        <section key={d.operation_id} style={{minWidth:0, overflowWrap:"anywhere"}}>
          <h3>{ru ? "Связанная диагностика" : "Linked diagnostic"}</h3>
          <p>{ru ? "Операция" : "Operation"} · {d.operation_id}</p>
          <small>{ru ? "Диагностическая запись OP" : "OP diagnostic record"} · {date(d.created)}</small>
          <p>{ru ? "Статус исполнения неизвестен" : "Execution status unknown"}</p>
        </section>)}
      </details>
      </>}
      {actionMode === "escalate" && canEscalate(card) && <form onSubmit={e => {
        e.preventDefault();
        const fields = new FormData(e.currentTarget);
        if (fields.get("target") === card.escalation_target)
          void save(card, "escalate", String(fields.get("reason")));
      }}>
        <p>{ru ? "Обращение перейдёт на вторую линию без текущего исполнителя." : "The ticket will move to second-line support without the current assignee."}</p>
        <label>{ru ? "Очередь для эскалации" : "Escalation queue"}
          <select name="target" style={field} required disabled={busy} defaultValue="">
            <option disabled value="">{ru ? "Выберите очередь" : "Choose queue"}</option>
            <option value={card.escalation_target}>{ru ? "Вторая линия проекта" : "Project second-line support"}</option>
          </select>
        </label>
        <label>{ru ? "Причина передачи" : "Transfer reason"}
          <select name="reason" style={field} required disabled={busy} defaultValue="">
            <option disabled value="">{ru ? "Выберите причину" : "Choose reason"}</option>
            <option value="COMPLEX_PERMISSION_CHECK">{ru ? "Проверка прав" : "Permission check"}</option>
            <option value="TIER2_ESCALATION">{ru ? "Нужен специалист" : "Specialist required"}</option>
          </select>
        </label>
        <button className="at-link" disabled={busy}>{ru ? "Передать и снять назначение" : "Transfer and unassign"}</button>
      </form>}
      {actionMode === "assign" && card.assignees.length > 0 && <form onSubmit={e => {
        e.preventDefault();
        void save(card, "assign", String(new FormData(e.currentTarget).get("staff")));
      }}>
        <fieldset className="r5-staff s4r6-options">
          <legend>{ru ? "Выберите сотрудника" : "Choose a staff member"}</legend>
          <small>{ru ? "Доступны только коды сотрудников." : "Only staff IDs are available."}</small>
          <div className="s4r6-list">{card.assignees.map(id => <label key={id}>
            <input type="radio" name="staff" required disabled={busy} value={id}/>
            {id === subjectId ? (ru ? "Я" : "Me") : id}
          </label>)}</div>
        </fieldset>
        <button className="r6-primary" disabled={busy}>{card.assignment === "UNASSIGNED"
          ? (ru ? "Назначить" : "Assign") : (ru ? "Переназначить" : "Reassign")}</button>
      </form>}
      {(["reply","note","close","reopen"] as const).map(action => {
        if (actionMode !== action || card[`can_${action}` as const] !== true) return null;
        const [label, button] = {
          reply:ru ? ["Ответ клиенту","Отправить ответ"] : ["Public reply","Send reply"],
          note:ru ? ["Внутренняя заметка · только команде","Добавить заметку"] : ["Internal note · team only","Add note"],
          close:ru ? ["Итог для клиента","Закрыть обращение"] : ["Outcome for customer","Close ticket"],
          reopen:ru ? ["Новое сообщение клиенту","Открыть повторно"] : ["New public message","Reopen ticket"],
        }[action];
        return <form data-message={action === "note" ? "note" : undefined} className={action === "note" ? "s2-note" : undefined} key={action} onSubmit={e => {e.preventDefault(); void save(card, action);}}>
          {action === "close" && <p>{ru ? "Закрытие не ограничивает клиента. Он увидит итог. Чтобы продолжить переписку, понадобится открыть обращение повторно."
            : "Closing does not restrict the customer. They will see the outcome. Further replies require reopening the ticket."}</p>}
          <ReplyField internal={action === "note"} label={label} value={texts[action]} required
            testId={"support-" + action} maxLength={2048} disabled={busy}
            recipient={action === "note" ? card.project : customer}
            onChange={value => setTexts(prev => ({...prev, [action]:value}))} />
          <button className={action === "close" ? "r4-danger" : "r4-primary"}
            disabled={busy || !texts[action].trim()}>{button}</button>
        </form>;
      })}
    </article>}
    {result && !actionMode && <button type="button" className="at-link" disabled={busy} onClick={() => navigate({...query})}>
      {ru ? "Обновить" : "Refresh"}</button>}
  </section>;
}
