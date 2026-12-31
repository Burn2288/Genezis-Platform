import { useHelpPosition } from "./useHelpPosition";
import { HelpImages, useHelpFiles, type HelpFile } from "./HelpFiles";
import "./PlatformHelp.css";
import { R7FAQLink, R7Hint } from "./R7Support";
import { useEffect, useRef, useState } from "react";
import { callContract, newRequestId } from "../api/client";
import { SafeDialog } from "./SafeDialog";

type Props = {
  subjectId: string;
  ru: boolean;
  faq?: React.ReactNode;
  projectEntry?: React.ReactNode;
};
type State = "open" | "working" | "answered" | "closed";
type Item = {
  id: string;
  title: string;
  state: State;
  updated: string;
  project_id?: string | null;
  project_name?: string | null;
};
type Page = {
  items: Item[];
  more: boolean;
  projects: string[];
  project_names?: Record<string, string>;
};
type Ticket = Item & {
  category: string;
  version: number;
  events: { files?: HelpFile[]; staff: boolean; body: string | null; state: State; sent: string }[];
};
type Action = "list" | "get" | "create" | "reply" | "status";

export function PlatformHelp(props: Props) {
  return <Inbox key={props.subjectId} {...props} />;
}

function displayName(value: unknown) {
  const name = typeof value === "string" ? value.trim() : "";
  return /^ft-project-/i.test(name) ? "" : name;
}

function projectChoices(page: Page) {
  return page.projects.map(id => ({ id, name: displayName(page.project_names?.[id]) }))
    .filter(p => p.name);
}

function Inbox({ ru, faq, projectEntry }: Props) {
  const tr = (a: string, b: string) => (ru ? a : b);
  const states = {
    open: tr("Открыто", "Open"),
    working: tr("В работе", "In progress"),
    answered: tr("Получен ответ", "Answered"),
    closed: tr("Закрыто", "Closed"),
  };
  const categories: Record<string, string> = {
    account: tr("Аккаунт", "Account"),
    project: tr("Проект", "Project"),
    technical: tr("Техническая проблема", "Technical issue"),
    other: tr("Другое", "Other"),
  };
  const date = (s: string) =>
    new Date(s).toLocaleString(ru ? "ru-RU" : "en-GB");
  const [page, setPage] = useState<Page>();
  const [offset, setOffset] = useState(0);
  const [ticket, setTicket] = useState<Ticket>();
  const rememberPosition = useHelpPosition(ticket?.id, !!page);
  const attachments = useHelpFiles(ru, false, ticket?.id);
  const initialFiles = useHelpFiles(ru, false);
  const [compose, setCompose] = useState(false);
  const [category, setCategory] = useState("account");
  const [project, setProject] = useState("");
  const [title, setTitle] = useState("");
  const [body, setBody] = useState("");
  const [drafts, setDrafts] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const pending = useRef(false);
  const retries = useRef(new Map<string, string>());
  const recipient = tr(
    "Поддержка платформы GENEZIS",
    "GENEZIS platform support",
  );
  const related = tr("Связанный проект", "Related project");
  const choices = page ? projectChoices(page) : [];
  const selected = choices.find(p => p.id === project);
  function projectLabel(item: Item) {
    // History may outlive access. Never reuse names from the picker.
    if (!item.project_id && !item.project_name) return null;
    return <span className="r84-help-project">
      <small>{related}</small>
      <bdi>{displayName(item.project_name) || tr("Проект недоступен", "Project unavailable")}</bdi>
    </span>;
  }
  const working = tr("Выполняется…", "Working…");
  const refresh = tr("Обновить", "Refresh");
  const send = tr("Отправить", "Send");
  const reply = ticket ? (drafts[ticket.id] ?? "") : "";

  async function run(
    action: Action,
    fields: Record<string, unknown> = {},
  ) {
    if (pending.current) return;
    pending.current = true;
    setBusy(true);
    setError("");
    setNotice("");
    const write = action !== "list" && action !== "get";
    try {
      const sending = action === "reply" ? attachments : action === "create" ? initialFiles : undefined;
      const input = {action, ...fields, staff:false, ...(sending ? {files:await sending.upload()} : {})};
      const key = JSON.stringify(input);
      const request_id = retries.current.get(key) ?? newRequestId("help");
      if (write) retries.current.set(key, request_id);
      const { result } = await callContract<Page | { ticket: Ticket }>(
        "FT.platform.admin.v1",
        { request_id, operation: "platform_help", input },
        { mutation: true },
      );
      if ("ticket" in result) {
        setTicket(result.ticket);
        if (action === "create") {
          setCompose(false);
          setTitle("");
          setBody("");
          setCategory("account");
          setProject("");
          setNotice(
            tr("Обращение отправлено в GENEZIS", "Ticket sent to GENEZIS"),
          );
        }
        if (action === "reply")
          setDrafts((d) => ({ ...d, [result.ticket.id]: "" }));
      } else {
        setPage(result);
        setProject(previous => projectChoices(result).some(p => p.id === previous) ? previous : "");
        setOffset(Number(fields.offset ?? 0));
        setTicket(undefined);
      }
      sending?.clear();
      retries.current.delete(key);
    } catch (e) {
      const status = (e as { httpStatus?: number })?.httpStatus;
      if (status === 403) {
        setProject("");
        setPage(undefined);
        setTicket(undefined);
      }
      setError(
        status === 403
          ? tr(
              "Проверьте доступ и выбранный проект.",
              "Check access and the selected project.",
            )
          : status === 409
            ? tr(
                "Обращение изменилось. Обновите его перед отправкой.",
                "Ticket changed. Refresh before sending.",
              )
            : write
              ? tr(
                  "Отправка не подтверждена. Повторите попытку.",
                  "Submission unconfirmed. Try again.",
                )
              : tr(
                  "Не удалось загрузить обращения. Обновите список.",
                  "Could not load tickets. Refresh to retry.",
                ),
      );
    } finally {
      pending.current = false;
      setBusy(false);
    }
  }

  useEffect(() => {
    void run("list");
  }, []);
  const list = (start: number) => run("list", { offset: start });
  const feedback = (
    <>
      {busy && <p role="status">{working}</p>}
      {error && <p role="alert">{error}</p>}
      {notice && <p role="status">{notice}</p>}
    </>
  );
  const create = tr("Создать обращение", "Create ticket");
  const change = (state: State) =>
    ticket && run("status", { id: ticket.id, version: ticket.version, state });
  return (
    <section className="stack-md" data-r7-help="" aria-busy={busy}>
      <div className="r3-title r82-help-title">
        <h1>
          {ticket && <button type="button" className="r4-back r7-back r82-route-back" data-r4-back
            aria-label={tr("К истории", "Back to history")} disabled={busy}
            onClick={() => list(offset)}>‹</button>}
          {tr("Поддержка", "Support")}
        </h1>
        {!ticket && faq && <R7FAQLink en={!ru} compact />}
        <button className="r7-icon-action" type="button" disabled={busy} aria-label={refresh}
          onClick={() => ticket ? run("get",{id:ticket.id}) : list(offset)}>↻</button>
        <R7Hint ru={ru} title={recipient} detail={tr("Обращения получает команда GENEZIS. Выбор проекта добавляет его к вопросу, но не меняет получателя.",
          "GENEZIS receives these tickets. Selecting a project adds context without changing the recipient.")}/>
      </div>
      <section className="at-box r7-history">
      {!ticket && <strong>{recipient}</strong>}
      {!compose && feedback}
      {!ticket ? (
        <>
            <button
              type="button"
              className="r4-primary"
              disabled={busy}
              onClick={() => {
                setError("");
                rememberPosition();
                setCompose(true);
              }}
            >
              {create}
            </button>
          {page?.items.length === 0 && (
            <p>{tr("Обращений пока нет", "No tickets yet")}</p>
          )}
          <div className="r51-list r6-list">
            {page?.items.map((row) => (
              <button
                type="button"
                className="r51-row r6-row r84-help-row"
                key={row.id}
                disabled={busy}
                onClick={() => { rememberPosition(); void run("get", { id: row.id }); }}
              >
                <span className="r84-help-summary">
                  <strong>{row.title}</strong>
                  {projectLabel(row)}
                </span>
                <small>
                  {states[row.state]} · {date(row.updated)}
                </small>
              </button>
            ))}
          </div>
          {offset > 0 && (
            <button
              type="button"
              disabled={busy}
              onClick={() => list(offset - 20)}
            >
              {tr("Предыдущие", "Previous")}
            </button>
          )}
          {page?.more && (
            <button
              type="button"
              disabled={busy}
              onClick={() => list(offset + 20)}
            >
              {tr("Следующие", "Next")}
            </button>
          )}
        </>
      ) : (
        <>
          <small>{recipient}</small>
          <h3>{ticket.title}</h3>
          <p>
            {categories[ticket.category]} · {states[ticket.state]}
          </p>
          {projectLabel(ticket)}
          <div className="r6-list s6-list">
            {ticket.events.map((event, index) => (
              <article key={index}>
                <strong>
                  {event.staff ? "GENEZIS" : tr("Вы", "You")}
                </strong>
                <small>
                  {" "}
                  · {date(event.sent)} · {states[event.state]}
                </small>
          <HelpImages files={event.files} ru={ru} staff={false}/>
                {event.body && (
                  <p
                    style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}
                  >
                    {event.body}
                  </p>
                )}
              </article>
            ))}
          </div>
          {ticket.state !== "closed" && (
            <>
              <form
                className="r4-form"
                onSubmit={(e) => {
                  e.preventDefault();
                  if (reply.trim())
                    void run("reply", {
                      id: ticket.id,
                      version: ticket.version,
                      body: reply.trim(),
                    });
                }}
              >
                <label>
                  {tr("Ответ", "Reply")}
                  <textarea
                    required
                    disabled={busy}
                    maxLength={4000}
                    value={reply}
                    onChange={(e) =>
                      setDrafts({ ...drafts, [ticket.id]: e.target.value })
                    }
                  />
                </label>
          <div className="r85-help-send">{attachments.picker(busy)}
                <button className="r4-primary" disabled={attachments.busy || busy || !reply.trim()}>
                  {send}
                </button></div>
              </form>
              <button
                type="button"
                className="r4-secondary"
                disabled={busy || !!reply.trim()}
                onClick={() => change("closed")}
              >
                {tr("Закрыть обращение", "Close ticket")}
              </button>
            </>
          )}
        </>
      )}
      </section>
      {!ticket && faq}
      {!ticket && projectEntry}
      <SafeDialog
        open={compose}
        title={create}
        onClose={() => {
          if (!pending.current) {
            setCompose(false);
            setError("");
          }
        }}
      >
        <form
          className="r4-form r6-stack r84-help-compose"
          onSubmit={(e) => {
            e.preventDefault();
            if (title.trim() && body.trim())
              void run("create", {
                title: title.trim(),
                category,
                body: body.trim(),
                project_id: selected?.id ?? null,
              });
          }}
        >
          <p>
            {tr("Получатель", "Recipient")} · {recipient}
          </p>
          <label>
            {tr("Категория", "Category")}
            <select
              disabled={busy}
              value={category}
              onChange={(e) => setCategory(e.target.value)}
            >
              {Object.entries(categories).map(([id, name]) => (
                <option value={id} key={id}>
                  {name}
                </option>
              ))}
            </select>
          </label>
          {choices.length > 0 && (
            <label>
              {related}
              <select
                disabled={busy}
                value={selected?.id ?? ""}
                onChange={(e) => setProject(e.target.value)}
              >
                <option value="">{tr("Без проекта", "No project")}</option>
                {choices.map(({ id, name }) => (
                  <option key={id} value={id}>{name}</option>
                ))}
              </select>
              {selected && <bdi className="r84-help-project">{selected.name}</bdi>}
            </label>
          )}
          <label>
            {tr("Тема", "Subject")}
            <input
              required
              maxLength={120}
              disabled={busy}
              value={title}
              onChange={(e) => setTitle(e.target.value)}
            />
          </label>
          <label>
            {tr("Сообщение", "Message")}
            <textarea
              rows={3}
              required
              maxLength={4000}
              disabled={busy}
              value={body}
              onChange={(e) => setBody(e.target.value)}
            />
          </label>
          <div className="r85-help-send">{initialFiles.picker(busy)}
          {feedback}
          <button
            className="r4-primary"
            disabled={initialFiles.busy || busy || !title.trim() || !body.trim()}
          >
            {busy ? working : send}
          </button></div>
        </form>
      </SafeDialog>
    </section>
  );
}
