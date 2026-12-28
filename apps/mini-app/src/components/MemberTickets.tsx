import "./S4R6.css";
import { ReplyField } from "./ReplyField";
import "../components/s4.css";
import { useEffect, useRef, useState } from "react";
import { newIdempotencyKey, newRequestId } from "../api/client";
import { ftRequest } from "../api/ftRequest";
import type { SupportTicketWire } from "../api/portal";
import { useSession } from "../state/sessionContext";

type Props = { projectId: string; communityId: string; locale: "ru" | "en" };
type Action = "list" | "read" | "create" | "reply" | "reopen";
type MemberTicket = SupportTicketWire & { can_reopen?: boolean };
const states: Record<string, [string, string]> = {
  OPEN: ["Открыто", "Open"],
  ASSIGNED: ["Назначен исполнитель", "Assigned"],
  ESCALATED: ["Передано выше", "Escalated"],
  REOPENED: ["Открыто повторно", "Reopened"],
  CLOSED: ["Закрыто", "Closed"],
};

export function MemberTickets({ projectId, communityId, locale }: Props) {
  const { sessionKey, subjectId } = useSession();
  if (!sessionKey || !subjectId || !projectId || !communityId)
    return <p role="alert">{locale === "ru" ? "Обращения недоступны." : "Tickets unavailable."}</p>;
  return <Tickets key={JSON.stringify([sessionKey, subjectId, projectId, communityId])}
    projectId={projectId} communityId={communityId} locale={locale} subject={subjectId} />;
}

function Tickets({ projectId, communityId, locale, subject }: Props & { subject: string }) {
  const ru = locale === "ru";
  const [rows, setRows] = useState<SupportTicketWire[]>();
  const [active, select] = useState<MemberTicket>();
  const [title, setTitle] = useState("");
  const [body, setBody] = useState("");
  const [draft, setDraft] = useState<{ id: string; text: string }>();
  const reply = draft && draft.id === active?.ticket_id ? draft.text : "";
  const lastReply = useRef<{ content: string; key: string } | null>(null);
  const [busy, wait] = useState(true);
  const [error, fail] = useState("");
  const [created, confirm] = useState(false);
  const flight = useRef<AbortController | null>(null);
  const attempt = useRef<{ content: string; key: string } | null>(null);

  function own(ticket: SupportTicketWire) {
    if (ticket.tenant_id !== projectId || ticket.community_id !== communityId ||
        ticket.author_subject_id !== subject || !ticket.ticket_id?.trim() ||
        typeof ticket.subject_title !== "string" || typeof ticket.body !== "string" ||
        !Array.isArray(ticket.messages)) throw Error();
    return { ...ticket, messages: ticket.messages.filter(m =>
      m.visibility === "PUBLIC" && typeof m.body === "string") };
  }

  async function run(action: Action, id?: string) {
    if (flight.current) return;
    const controller = new AbortController();
    flight.current = controller;
    const { signal } = controller;
    wait(true);
    fail("");
    confirm(false);
    try {
      const request_id = newRequestId("member-ticket");
      const call = <T,>(input: object, key?: string, version = 1) => ftRequest<T>("projects", {
        op: "member_ticket", project_id: projectId, command: `CR-11.ticket.${action}.v1`,
        request: { request_id, input, ...(key && { idempotency_key: key, expected_version: version }) },
      }, signal);
      if (action === "list") {
        const result = await call<{ tickets: SupportTicketWire[] }>({ view: "MY", community_id: communityId });
        if (signal.aborted) return;
        setRows(result.tickets.map(own));
        select(undefined);
      } else if (action === "read") {
        if (!id || !rows?.some(row => row.ticket_id === id)) throw Error();
        const result = await call<{ ticket: SupportTicketWire }>({ ticket_id: id });
        if (signal.aborted) return;
        const ticket = own(result.ticket);
        if (ticket.ticket_id !== id) throw Error();
        select(ticket);
        setRows(rows.map(row => row.ticket_id === id ? ticket : row));
      } else if (action === "reply" || action === "reopen") {
        const reopen = action === "reopen";
        if (!active || !rows || (active.state === "CLOSED") !== reopen ||
            (reopen && active.can_reopen !== true) || !reply.trim() ||
            !Number.isSafeInteger(active.version) || active.version < 1) throw Error();
        const input = { ticket_id: active.ticket_id, body: reply.trim(), ...(!reopen && {visibility: "PUBLIC"}) };
        const content = JSON.stringify([input, active.version]);
        if (lastReply.current?.content !== content)
          lastReply.current = { content, key: newIdempotencyKey("member-reply") };
        const result = await call<{ ticket: SupportTicketWire }>(input, lastReply.current.key, active.version);
        if (signal.aborted) return;
        const ticket = own(result.ticket);
        if (ticket.ticket_id !== active.ticket_id || ticket.version !== active.version + 1 ||
            (reopen && ticket.state !== "OPEN")) throw Error();
        select(ticket);
        setRows(rows.map(row => row.ticket_id === ticket.ticket_id ? ticket : row));
        setDraft(undefined);
        lastReply.current = null;
      } else {
        const input = { kind: "GENERAL", community_id: communityId, subject_title: title.trim(), body: body.trim() };
        if (!rows || !input.subject_title || !input.body) return;
        const content = JSON.stringify(input);
        if (attempt.current?.content !== content)
          attempt.current = { content, key: newIdempotencyKey("member-ticket") };
        const result = await call<{ ticket: SupportTicketWire }>(input, attempt.current.key);
        if (signal.aborted) return;
        const ticket = own(result.ticket);
        if (ticket.kind !== "GENERAL") throw Error();
        setRows([ticket, ...rows.filter(row => row.ticket_id !== ticket.ticket_id)]);
        select(ticket);
        setTitle("");
        setBody("");
        attempt.current = null;
        confirm(true);
      }
    } catch (err) {
      if (signal.aborted) return;
      const code = err instanceof Error ? err.message : "";
      if ((action === "reply" || action === "reopen") && code !== "401" && code !== "403") {
        fail(ru ? "Отправка не подтверждена. Обновите обращение и проверьте переписку."
          : "Message unconfirmed. Refresh the ticket and check the conversation.");
        return;
      }
      select(undefined);
      if (code === "401" || code === "403") {
        setDraft(undefined);
        setRows(undefined);
        fail(ru ? "Нет доступа к обращениям. Проверьте, что вы вошли в приглашённый аккаунт и участие в проекте действует."
          : "Access denied. Check that you are signed in with the invited account and still belong to this project.");
      } else if (action === "create") {
        fail(ru ? "Отправка не подтверждена. Обновите список перед повтором."
          : "Submission unconfirmed. Refresh the list before retrying.");
      } else {
        setRows(undefined);
        fail(ru ? "Не удалось загрузить обращения. Обновите список." : "Could not load tickets. Refresh the list.");
      }
    } finally {
      if (!signal.aborted) {
        flight.current = null;
        wait(false);
      }
    }
  }

  useEffect(() => {
    void run("list");
    return () => {
      flight.current?.abort();
      flight.current = null;
    };
  }, []);

  const [query, search] = useState("");
  const hasDraft = !!(title || body);
  const status = (state: string) => Object.hasOwn(states, state)
    ? states[state][ru ? 0 : 1] : (ru ? "Статус неизвестен" : "Unknown status");
  const visible = rows?.filter(row => row.subject_title.toLowerCase().includes(query.trim().toLowerCase()));
  return <section data-s4r6="" data-r4-level={active ? "member-ticket" : undefined} className="at-box s4-panel stack-sm" style={{ minWidth: 0, overflowWrap: "anywhere" }}>
    <h2>{ru ? "Мои обращения" : "My tickets"}</h2>
    {busy && <p role="status">{ru ? "Проверяем данные…" : "Checking…"}</p>}
    {error && <p role="alert">{error}</p>}
    {created && <p role="status">{ru ? "Обращение отправлено." : "Ticket submitted."}</p>}
    {active ? <>
      <button type="button" data-r4-back className="r4-back" disabled={busy} onClick={() => void run("list")}>
        {ru ? "К списку обращений" : "Back to tickets"}
      </button>
      <h3>{active.subject_title}</h3>
      <strong>{status(active.state)}</strong>
      <p data-message="customer" style={{ whiteSpace: "pre-wrap" }}><strong>{ru ? "Вы" : "You"}</strong><br/>{active.body}</p>
      {active.state !== "CLOSED" && !active.messages.some(m => m.author_subject_id !== subject) &&
        <small>{ru ? "Ответа поддержки пока нет." : "No support reply yet."}</small>}
      {active.messages.map(m => <article data-message={m.author_subject_id === subject ? "customer" : "staff"} key={m.message_id}>
        <strong>{m.author_subject_id === subject ? (ru ? "Вы" : "You") : (ru ? "Поддержка" : "Support")}</strong>
        <p style={{ whiteSpace: "pre-wrap" }}>{m.body}</p>
      </article>)}
      {active.state === "CLOSED" && active.resolution_note && <article data-message="event">
        <strong>{ru ? "Итог обращения" : "Resolution"}</strong>
        <p style={{whiteSpace:"pre-wrap"}}>{active.resolution_note}</p>
      </article>}
      {active.state === "CLOSED" && <small>{active.can_reopen === true
        ? (ru ? "В течение 7 дней после закрытия можно продолжить переписку." : "You can reopen this ticket within 7 days of closure.")
        : (ru ? "Если вопрос остался, создайте новое обращение." : "If you still need help, open a new ticket.")}</small>}
      {(active.state !== "CLOSED" || active.can_reopen === true) && <form className="stack-sm" onSubmit={e => {
        e.preventDefault();
        void run(active.state === "CLOSED" ? "reopen" : "reply");
      }}>
        <ReplyField internal={false} recipient={ru ? "Поддержка сообщества" : "Community support"}
          label={active.state === "CLOSED" ? (ru ? "Что осталось нерешённым?" : "What is still unresolved?")
            : (ru ? "Уточнение для поддержки" : "Follow up with support")}
          required maxLength={2048} disabled={busy} value={reply}
          onChange={text => setDraft({ id: active.ticket_id, text })} />
        <button className="r6-primary" disabled={busy || !reply.trim()}>{active.state === "CLOSED"
          ? (ru ? "Открыть снова и отправить" : "Reopen and send")
          : (ru ? "Отправить уточнение" : "Send follow-up")}</button>
      </form>}
      <button type="button" disabled={busy} onClick={() => void run("read", active.ticket_id)}>
        {ru ? "Обновить обращение" : "Refresh ticket"}
      </button>
    </> : <>
      <button type="button" disabled={busy} onClick={() => void run("list")}>
        {ru ? "Обновить список" : "Refresh list"}
      </button>
      {(rows || hasDraft) && (
        <details open={hasDraft && !rows ? true : undefined}>
          <summary>{ru ? "Новое обращение" : "New ticket"}</summary>
          {hasDraft && error && <small role="status">{ru
            ? "Черновик останется на этом экране до выхода. Обновите список здесь, не закрывая страницу."
            : "Your draft stays on this screen until you leave. Refresh the list without closing the page."}</small>}
          <form className="stack-sm" onSubmit={e => { e.preventDefault(); void run("create"); }}>
            <label style={{ display: "grid", gridTemplateColumns: "minmax(0, 1fr)", minWidth: 0 }}>
              <span>{ru ? "Тема" : "Subject"}</span>
              <input style={{ width: "100%", minWidth: 0, boxSizing: "border-box" }}
                required maxLength={256} disabled={busy} value={title} onChange={e => setTitle(e.target.value)} />
            </label>
            <label style={{ display: "grid", gridTemplateColumns: "minmax(0, 1fr)", minWidth: 0 }}>
              <span>{ru ? "Сообщение" : "Message"}</span>
              <textarea style={{ width: "100%", minWidth: 0, boxSizing: "border-box" }}
                required maxLength={2048} disabled={busy} value={body} onChange={e => setBody(e.target.value)} />
            </label>
            <button className="r6-primary" disabled={busy || !rows || !title.trim() || !body.trim()}>{ru ? "Отправить" : "Submit"}</button>
          </form>
        </details>
      )}
      {rows && <>
        {!busy && !error && !rows.length && <p>{ru ? "Обращений пока нет." : "No tickets yet."}</p>}
        {!!rows.length && <div className="s4-controls">
          <input type="search" autoComplete="off" value={query} onChange={e => search(e.target.value)}
            aria-label={ru ? "Поиск обращений" : "Find tickets"} placeholder={ru ? "Тема обращения" : "Ticket subject"} />
          <small role="status">{ru ? "Найдено" : "Found"} · {visible?.length} / {rows.length}</small>
        </div>}
        {visible?.length === 0 && rows.length > 0 && <button type="button" onClick={() => search("")}>
          {ru ? "Нет совпадений · очистить поиск" : "No matches · clear search"}</button>}
        <div className="r6-list s4r6-list">
        {visible?.map(row => <button className="r6-row s4r6-link" type="button" key={row.ticket_id} disabled={busy}
          onClick={() => void run("read", row.ticket_id)}>
          <strong>{row.subject_title}</strong><small>{status(row.state)}</small>
        </button>)}
        </div>
      </>}
    </>}
  </section>;
}
