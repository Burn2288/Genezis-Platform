import {createContext, useContext} from "react";
import { R7FAQLink } from "../components/R7Support";
import "../components/Support61.css";
import "../components/S4R6.css";
import { ReplyField } from "../components/ReplyField";
import { R3Title } from "../components/R3";
import "../components/s4.css";
/**
 * DEV-36 S3 Support Tickets, Appeals & OP Escalation Workspace (`/app/support`).
 *
 * Server-backed workspace wired to:
 * - `CR-19.portal.projection.v1`
 * - `CR-11.ticket.{create,assign,reply,escalate,close,reopen,link_diagnostic}.v1`
 * - `CR-11.appeal.review.v1`
 * - `CR-14.op.case.open.v1`, `CR-14.op.jit.{request,decide,revoke}.v1`
 * - `CR-10.op.case.diagnostics.read.v1`
 *
 * Resets transient banners on locale switch (`ru <-> en`), enforces fail-closed
 * `FORBIDDEN` / `OFFLINE_LIMITED` handling, and stays overflow-safe at 320px.
 */
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { ftRequest } from "../api/ftRequest";
import { callContract, newRequestId, newIdempotencyKey, isApiError } from "../api/client";
import {
  assignSupportTicket,
  closeSupportTicket,
  createSupportTicket,
  decideOpJit,
  escalateSupportTicket,
  fetchPortalProjection,
  getSupportAvailability,
  type SupportHoursWire,
  linkTicketDiagnostic,
  openOpCase,
  readOpCaseDiagnostics,
  reopenSupportTicket,
  replySupportTicket,
  requestOpJit,
  reviewSupportAppeal,
  revokeOpJit,
  type AppealDecision,
  type OpDiagnosticsReadResult,
  type OpJitDecision,
  type PortalProjectionResult,
  type SupportTicketWire,
  type TicketKind,
  type TicketMessageVisibility,
} from "../api/portal";
import type { ApiError } from "../api/types";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import {
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
} from "../components/StateViews";
import { StatusBadge } from "../components/StatusBadge";
import { SupportOpCasePanel } from "../components/SupportOpCasePanel";
import { SupportTicketsPanel } from "../components/SupportTicketsPanel";
import { useI18n } from "../i18n";
import { PORTAL_COPY, mapPortalErrorCode } from "../i18n/portalCopy";

export interface PortalScreenProps {
  readonly locale: "ru" | "en";
  readonly activeTenantId: string;
  readonly subjectId: string;
  readonly permittedActions: readonly string[];
}

type LoadPhase = "LOADING" | "READY" | "FORBIDDEN" | "OFFLINE_LIMITED" | "ERROR";

function isVersionConflictCode(code: string): boolean {
  return (
    code === "VERSION_CONFLICT" ||
    code === "PLAN_VERSION_CONFLICT" ||
    code === "EXPECTED_VERSION_MISMATCH"
  );
}

import { useHome } from "../state/homeContext";
import { PersonalHelp, ProjectFAQ, supportZone, formatSupportTime as formatTime } from "../components/PersonalHelp";

const personalCopy = {
  ru: {
    states: new Map([
      ["OPEN", "Открыто"],
      ["CLOSED", "Закрыто"],
      ["ASSIGNED", "В работе"],
      ["ESCALATED", "Передано специалисту"],
      ["REOPENED", "Открыто повторно"],
    ]),
    you: "Вы",
    support: "Поддержка",
    loading: "Загружаем обращения…",
    conflict:
      "Обращение изменилось. Проверьте историю перед повторной отправкой.",
    denied: "Нет доступа к этому действию. Обновите историю.",
    unconfirmed:
      "Не удалось подтвердить отправку. Проверьте историю перед повторной попыткой.",
    checking: "Проверяем доступ к обращениям…",
    mine: "Мои обращения",
    offline: "Нет связи. Показана последняя загруженная история.",
    empty: "У вас пока нет обращений.",
    unknown: "Статус уточняется",
    create: "Новое обращение",
    readOnly: "Доступен только просмотр истории.",
    refresh: "Обновить историю",
    reason: "Что случилось?",
    question: "Вопрос в поддержку",
    appeal: "Обжаловать ограничение от",
    subject: "Тема",
    message: "Сообщение",
    safety: "Не отправляйте пароли, токены и коды подтверждения.",
    send: "Отправить обращение",
    cancel: "Отмена",
    closed: "Обращение закрыто.",
    whyReopen: "Почему вопрос ещё не решён?",
    reply: "Ваш ответ",
    reopen: "Открыть снова",
    sendReply: "Отправить ответ",
    sending: "Отправляем…",
    workspace: "Рабочая панель поддержки",
    projects: "К проектам",
  },
  en: {
    states: new Map([
      ["OPEN", "Open"],
      ["CLOSED", "Closed"],
      ["ASSIGNED", "In progress"],
      ["ESCALATED", "Escalated"],
      ["REOPENED", "Reopened"],
    ]),
    you: "You",
    support: "Support",
    loading: "Loading requests…",
    conflict:
      "This request has changed. Check the history before sending again.",
    denied: "You don’t have permission to do that. Refresh your history.",
    unconfirmed:
      "We couldn’t confirm delivery. Check your history before trying again.",
    checking: "Checking access to your requests…",
    mine: "My requests",
    offline: "You’re offline. This is the last available history.",
    empty: "You haven’t submitted any requests yet.",
    unknown: "Status pending",
    create: "New request",
    readOnly: "You can only view your request history.",
    refresh: "Refresh history",
    reason: "What happened?",
    question: "Ask support",
    appeal: "Appeal the restriction dated",
    subject: "Subject",
    message: "Message",
    safety: "Never share passwords, tokens or verification codes.",
    send: "Submit request",
    cancel: "Cancel",
    closed: "This request is closed.",
    whyReopen: "What still needs to be resolved?",
    reply: "Your reply",
    reopen: "Reopen request",
    sendReply: "Send reply",
    sending: "Sending…",
    workspace: "Support workspace",
    projects: "Go to projects",
  },
};

const field = {
  width: "100%",
  minHeight: 48,
  padding: 10,
  font: "inherit",
  color: "inherit",
  background: "var(--bg-subtle, var(--bg-canvas))",
  border: "1px solid var(--border-strong, var(--ink-secondary))",
  borderRadius: 12,
  boxSizing: "border-box",
} as const;
type SupportZone = ReturnType<typeof supportZone>;
function Message({
  zone,
  own,
  body,
  time,
}: {
  zone: SupportZone;
  own: boolean;
  body: string;
  time: string;
}) {
  const { locale } = useI18n();
  const text = personalCopy[locale];
  return (
    <article data-message={own ? "customer" : "staff"}
      style={{
        background: own ? "var(--accent-soft)" : "var(--bg-subtle, var(--bg-canvas))",
        borderRadius: 14,
        padding: 12,
      }}
    >
      <strong>{own ? text.you : text.support}</strong>{" "}
      <small>{formatTime(time, locale, zone)}</small>
      <p style={{ whiteSpace: "pre-wrap", margin: "6px 0 0" }}>{body}</p>
    </article>
  );
}

type SupportProps = PortalScreenProps & {
  composeFor?: {projectId:string; communityId:string; onCancel:() => void};
  openProjects?: () => void; supportContacts?: unknown; userTimezone?: string; defaultTimezone?: string };
export const ComposeTarget = createContext<SupportProps["composeFor"]>(undefined);
export function SupportView(props: SupportProps) {
  const composeFor = useContext(ComposeTarget);
  return props.openProjects ? (
    <PersonalSupport {...props} composeFor={props.composeFor ?? composeFor} openProjects={props.openProjects} />
  ) : (
    <SupportWorkspace {...props} />
  );
}

function PersonalSupport(props: SupportProps & { openProjects: () => void }) {
  const text = personalCopy[props.locale];
  const home = useHome();
  const communityId = home.activeCommunityId;
  if (home.viewState === "LOADING")
    return <p role="status">{text.loading}</p>;
  const target = props.composeFor;
  if (target && (target.projectId !== props.activeTenantId ||
      target.communityId !== communityId || home.lastError ||
      home.activeProject?.project_id !== target.projectId ||
      home.activeProject.community_id !== target.communityId ||
      home.homeContext?.subject_id !== props.subjectId ||
      home.homeContext?.active_project_id !== target.projectId ||
      home.homeContext?.active_community_id !== target.communityId ||
      home.homeRead?.community_id !== target.communityId)) {
    return <section className="r6-panel r6-stack">
      <p role="status">{props.locale === "ru"
        ? "Поддержка выбранного проекта недоступна. Проверьте выбор проекта и доступ."
        : "Support is unavailable for the selected project. Check the project and your access."}</p>
      <button type="button" data-r4-back onClick={target.onCancel}>
        {props.locale === "ru" ? "Назад" : "Back"}</button>
    </section>;
  }
  if (
    home.lastError ||
    !communityId ||
    !props.subjectId ||
    !props.activeTenantId ||
    home.homeContext?.subject_id !== props.subjectId ||
    home.homeContext.active_project_id !== props.activeTenantId ||
    home.homeContext.active_community_id !== communityId ||
    home.activeProject?.project_id !== props.activeTenantId ||
    home.activeProject.community_id !== communityId ||
    home.homeRead?.community_id !== communityId
  )
    return (
      <PersonalHelp
        contacts={props.supportContacts} userTimezone={props.userTimezone} defaultTimezone={props.defaultTimezone}
        openProjects={props.openProjects}
        retry={home.lastError || home.activeProject || home.homeContext?.active_project_id
          ? () => void home.refreshHome()
          : undefined}
      />
    );
  return (
    <SupportWorkspace
      key={JSON.stringify([props.subjectId, props.activeTenantId, communityId, !!target])}
      {...props}
      communityId={communityId}
      projectName={home.activeProject.name}
    />
  );
}

type QueueTicket = SupportTicketWire & {
  can_reply?: boolean;
  can_note?: boolean;
  diagnostic_operations?: string[];
  can_review?: boolean;
  review_basis?: {restriction_id:string; resource_id:string; kind:string; reason_code:string};
  can_close?: boolean;
  can_reopen?: boolean;
  escalation_target?: string;
};

type QueueAction =
  | {kind: "link"; operation: string}
  | {kind: "close"; note: string}
  | {kind: "reopen"; body: string}
  | {kind: "review"; decision: AppealDecision; reason: string}
  | {kind: "assign"; subject: string}
  | {kind: "reply"; visibility: "PUBLIC" | "INTERNAL"; body: string}
  | {kind: "escalate"; target: string; reason: string};

type QueuePage = {
  view: string;
  tenant_id: string;
  community_id: string;
  tickets: QueueTicket[];
  assignees: string[];
};

function reopened(t: SupportTicketWire, before: SupportTicketWire, viewer: string, body: string) {
  const last = t.messages.at(-1);
  return t.ticket_id === before.ticket_id && t.tenant_id === before.tenant_id &&
    t.community_id === before.community_id && t.version === before.version + 1 &&
    t.state === "OPEN" && t.assignee_id === null && t.resolution_note === null &&
    last?.visibility === "PUBLIC" && last.author_subject_id === viewer && last.body === body &&
    !before.messages.some(m => m.message_id === last.message_id) &&
    (!before.resolution_note || t.messages.slice(0, -1).some(m =>
      m.visibility === "PUBLIC" && m.body === before.resolution_note));
}

function appealDecision(ticket: SupportTicketWire, ru: boolean) {
  switch (ticket.appeal_decision) {
    case "UPHOLD": return ru ? "Ограничение оставлено в силе" : "Restriction upheld";
    case "REDUCE": return ru ? "Принято решение смягчить ограничение" : "Decision to reduce the restriction";
    case "OVERTURN": return ru ? "Принято решение отменить ограничение" : "Decision to lift the restriction";
    default: return null;
  }
}

function appealResult(ticket: SupportTicketWire, ru: boolean) {
  if (ticket.kind !== "APPEAL") return null;
  const label = appealDecision(ticket, ru);
  const pending = ticket.appeal_decision == null && ticket.state !== "CLOSED";
  return <div role="status">
    <strong>{ru ? "Результат апелляции" : "Appeal result"}</strong>
    <p>{label ?? (pending ? (ru ? "Ожидает решения" : "Pending review")
      : (ru ? "Решение недоступно" : "Decision unavailable"))}</p>
    {label && <small>{ru ? "Исполнение меры проверяется отдельно" : "Enforcement is verified separately"}</small>}
  </div>;
}

export function StaffQueue(props: {
  tenant: string; community: string; locale: "ru" | "en"; disabled: boolean; viewer: string;
}) {
  const [visible, show] = useState(document.visibilityState === "visible");
  useEffect(() => {
    const update = () => show(document.visibilityState === "visible");
    document.addEventListener("visibilitychange", update);
    return () => document.removeEventListener("visibilitychange", update);
  }, []);
  return visible && !props.disabled
    ? <ProjectQueue {...props} zone={supportZone()} staffEntry />
    : <p role="status">{props.locale === "ru" ? "Для очереди нужно подключение." : "Connect to view the queue."}</p>;
}

function ProjectQueue({zone, tenant, community, locale, disabled, viewer, staffEntry, active}: {
  active?: boolean;
  staffEntry?: boolean;
  zone: SupportZone;
  viewer: string;
  tenant: string;
  community: string;
  locale: "ru" | "en";
  disabled: boolean;
}) {
  const ru = locale === "ru";
  const text = personalCopy[locale];
  const [page, setPage] = useState<QueuePage>();
  const [texts, setTexts] = useState<Record<string,string>>({});
  const [editor, choose] = useState<{ticket:string; mode:string}>();
  const draftKey = (t: QueueTicket, mode: string) => JSON.stringify([tenant,community,viewer,t.ticket_id,t.author_subject_id,mode]);
  const [query, search] = useState("");
  const [expandedId, setExpandedId] = useState<string>();
  function staffLabel(id: string) {
    if (id === viewer) return ru ? "Вы" : "You";
    const telegram = /^subj-tg-([1-9][0-9]{0,15})$/.exec(id);
    return telegram ? "Telegram № " + telegram[1] : id;
  }
  const [draft, setDraft] = useState<{id:string; decision:AppealDecision; reason:string}>();
  const [message, setMessage] = useState("");
  const [pending, setPending] = useState(false);
  const [kind, setKind] = useState("");
  const [state, setState] = useState("");
  const [assigned, setAssigned] = useState("");
  const request = useRef<AbortController | null>(null);
  useEffect(() => () => request.current?.abort(), []);

  async function refresh(ticket?: QueueTicket, action?: QueueAction) {
    if (disabled || request.current) return;
    const controller = new AbortController();
    request.current = controller;
    const signal = controller.signal;
    setMessage("");
    setPending(true);
    setPage(undefined);
    setDraft(undefined);
    let conflict = false;
    try {
      if (staffEntry && !action && !ticket) {
        // This existing FT entry binds a participant session, not ownership.
        const entered = await ftRequest<{ project_id: string }>("projects",
          { op: "owner_enter", project_id: tenant }, signal);
        if (signal.aborted || entered.project_id !== tenant) throw Error();
      }
      let messageId = "";
      const matches = (t: SupportTicketWire) => {
        if (!ticket || !action || t.ticket_id !== ticket.ticket_id || t.tenant_id !== tenant ||
            t.community_id !== community || t.version !== ticket.version + 1) return false;
        if (action.kind === "link") return t.state === ticket.state &&
          t.linked_diagnostics?.some(d => d.visibility === "OP_REDACTED" && d.operation_id === action.operation);
        if (action.kind === "review") return t.kind === "APPEAL" && t.restriction_id === ticket.restriction_id &&
          t.author_subject_id === ticket.author_subject_id && t.state === ticket.state &&
          t.appeal_decision === action.decision && t.appeal_reason_code === action.reason;
        if (action.kind === "close") return t.state === "CLOSED" && t.resolution_note === action.note;
        if (action.kind === "reopen") return reopened(t, ticket, viewer, action.body);
        if (action.kind === "assign") return t.assignee_id === action.subject && t.state === "ASSIGNED";
        if (action.kind === "escalate") return t.escalated_queue_id === action.target &&
          t.assignee_id === null && t.state === "OPEN";
        return Boolean(messageId) && t.state === ticket.state && t.messages.some(m =>
          m.message_id === messageId && m.author_subject_id === viewer &&
          m.visibility === action.visibility && m.body === action.body);
      };
      if (ticket && action) {
        const meta = {ticketId: ticket.ticket_id, expectedVersion: ticket.version, signal};
        let saved: SupportTicketWire;
        if (action.kind === "link") {
          if (!ticket.diagnostic_operations?.includes(action.operation)) throw new Error();
          saved = (await linkTicketDiagnostic(tenant, {...meta, operationId:action.operation})).result.ticket;
        } else if (action.kind === "review") {
          try {
            const {result} = await reviewSupportAppeal(tenant, {...meta, decision:action.decision, reasonCode:action.reason});
            if (result.restriction.restriction_id !== ticket.restriction_id ||
                result.restriction.tenant_id !== tenant || result.restriction.community_id !== community ||
                result.restriction.subject_id !== ticket.author_subject_id ||
                result.restriction.appeal_ticket_id !== ticket.ticket_id) throw new Error();
            saved = result.ticket;
          } catch (error) {
            if (!isApiError(error) || error.httpStatus !== 409) throw error;
            // Re-read only. A changed version always requires a new confirmation.
            conflict = true;
            saved = ticket;
          }
        } else if (action.kind === "close") {
          saved = (await closeSupportTicket(tenant, {...meta, resolutionNote: action.note})).result.ticket;
        } else if (action.kind === "reopen") {
          saved = (await reopenSupportTicket(tenant, {...meta, body: action.body})).result.ticket;
        } else if (action.kind === "assign") {
          saved = (await assignSupportTicket(tenant, {...meta, assigneeId: action.subject,
            reasonCode: "TRIAGE_ASSIGNED"})).result.ticket;
        } else if (action.kind === "reply") {
          const {result} = await replySupportTicket(tenant, {...meta, body: action.body, visibility: action.visibility});
          messageId = result.message_id;
          saved = result.ticket;
        } else {
          saved = (await escalateSupportTicket(tenant, {...meta, targetQueueId: action.target,
            reasonCode: action.reason})).result.ticket;
        }
        if (!conflict && !matches(saved)) throw new Error();
      }
      const {result} = await callContract<QueuePage>("CR-11.ticket.list.v1", {
        request_id: newRequestId("req-queue"),
        scope: {kind:"TENANT", tenant_id:tenant},
        input: {community_id:community, view:"QUEUE"},
      }, {mutation:false, signal});
      if (signal.aborted) return;
      if (result.tenant_id !== tenant || result.community_id !== community || result.view !== "QUEUE" ||
          !Array.isArray(result.assignees) || !result.assignees.every(id => typeof id === "string" && id.trim()) ||
          !Array.isArray(result.tickets) || !result.tickets.every(t => t.tenant_id === tenant &&
            t.community_id === community && Number.isSafeInteger(t.version) && t.version > 0)) throw new Error();
      setPage(result);
      if (ticket && action) {
        const updated = result.tickets.find(row => row.ticket_id === ticket.ticket_id);
        setExpandedId(updated?.ticket_id);
        if (updated) {
          if (state && state !== updated.state) setState("");
          if (assigned && (assigned === "yes") !== Boolean(updated.assignee_id)) setAssigned("");
        }
      }
      if (conflict && ticket && action?.kind === "review") {
        const current = result.tickets.find(t => t.ticket_id === ticket.ticket_id &&
          t.author_subject_id === ticket.author_subject_id && t.restriction_id === ticket.restriction_id &&
          t.kind === "APPEAL" && t.assignee_id === viewer && t.can_review === true && !t.appeal_decision);
        if (current) setDraft({id:current.ticket_id, decision:action.decision, reason:action.reason});
        setMessage(current ? (ru ? "Обращение изменилось. Проверьте данные и подтвердите решение снова."
          : "Ticket changed. Review the details and confirm again.")
          : (ru ? "Обращение изменилось. Решение не подтверждено." : "Ticket changed. Decision unconfirmed."));
        return;
      }
      if (action) {
        if (!result.tickets.some(matches)) throw new Error();
        if (ticket && (action.kind === "reply" || action.kind === "close" || action.kind === "reopen")) {
          const key = draftKey(ticket, action.kind === "reply" ? action.visibility : "outcome");
          setTexts(prev => ({...prev, [key]:""}));
          choose(undefined);
        }
        if (action.kind === "close" || action.kind === "reopen") {
          setState("");
          setAssigned("");
          setMessage(action.kind === "close" ? (ru ? "Обращение закрыто" : "Ticket closed")
            : (ru ? "Обращение открыто снова" : "Ticket reopened"));
        } else if (action.kind === "review") setMessage(ru ? "Решение сохранено" : "Decision saved");
        else if (action.kind === "link") setMessage(ru ? "Диагностика привязана" : "Diagnostic linked");
        else if (action.kind === "assign") setMessage(ru ? "Назначение сохранено" : "Assignment saved");
        else if (action.kind === "escalate") {
          setAssigned("");
          setState("");
          setMessage(ru ? "Обращение передано на вторую линию" : "Transferred to second-line support");
        } else setMessage(action.visibility === "INTERNAL"
          ? (ru ? "Внутренняя заметка сохранена" : "Internal note saved")
          : (ru ? "Ответ сохранён" : "Reply saved"));
      }
    } catch (error) {
      if (signal.aborted) return;
      if (isApiError(error) && error.httpStatus === 403)
        setMessage(ru ? "Доступ к очереди или назначению отозван" : "Queue or assignment access denied");
      else if (isApiError(error) && error.httpStatus === 409)
        setMessage(ru ? "Обращение изменилось. Обновите очередь." : "Ticket changed. Refresh the queue.");
      else setMessage(ticket ? (ru ? "Сохранение не подтверждено. Обновите очередь." : "Save unconfirmed. Refresh the queue.")
        : (ru ? "Не удалось загрузить очередь" : "Could not load the queue"));
    } finally {
      request.current = null;
      setPending(false);
    }
  }

  useEffect(() => {
    if (active && !disabled && !page && !message && !request.current) void refresh();
  }, [active, disabled]);

  const rows = page?.tickets.filter(t => t.subject_title.toLowerCase().includes(query.trim().toLowerCase()) && (!kind || kind === t.kind) && (!state || state === t.state) &&
    (!assigned || (assigned === "yes") === Boolean(t.assignee_id))) ?? [];
  return <section data-s4r6="" className="at-box s4-panel" data-testid="project-queue" style={{minWidth:0, overflowWrap:"anywhere"}}>
    <button type="button" className="at-link" disabled={pending || disabled} onClick={() => void refresh()}>
      {active ? (ru ? "Обновить очередь" : "Refresh queue") : (ru ? "Очередь проекта" : "Project queue")} {pending ? "…" : page ? "↻" : "›"}
    </button>
    <div role="status">{message}</div>
    {page && <>
      <details className="r4-section"><summary>{ru ? "Поиск и фильтры" : "Search and filters"} · {[query.trim(),state,assigned,kind].filter(Boolean).length}</summary>
      <div className="s4-controls">
        <input type="search" autoComplete="off" placeholder={ru ? "Поиск по теме" : "Search by subject"}
          aria-label={ru ? "Поиск по теме" : "Search by subject"} value={query} disabled={pending || !!draft}
          onChange={e => search(e.target.value)} />
        <small role="status">{ru ? "На странице" : "On this page"} · {rows.length} / {page.tickets.length}</small>
        {(query || state || assigned || kind) && <button type="button" disabled={pending || !!draft}
          onClick={() => { search(""); setKind(""); setAssigned(""); setState(""); }}>
          {ru ? "Сбросить фильтры" : "Reset filters"}
        </button>}
      </div>
      <select style={field} aria-label={ru ? "Категория" : "Category"} value={kind} onChange={e => setKind(e.target.value)}>
        <option value="">{ru ? "Все категории" : "All categories"}</option>
        <option value="GENERAL">{ru ? "Общие" : "General"}</option>
        <option value="COMPLAINT">{ru ? "Жалобы" : "Complaints"}</option>
        <option value="APPEAL">{ru ? "Апелляции" : "Appeals"}</option>
      </select>
      <select style={field} aria-label={ru ? "Статус" : "State"} value={state} onChange={e => setState(e.target.value)}>
        <option value="">{ru ? "Все статусы" : "All states"}</option>
        {Array.from(text.states, ([code,label]) => <option key={code} value={code}>{label}</option>)}
      </select>
      <select style={field} aria-label={ru ? "Назначение" : "Assignment"} value={assigned} onChange={e => setAssigned(e.target.value)}>
        <option value="">{ru ? "Все обращения" : "All tickets"}</option>
        <option value="no">{ru ? "Без ответственного" : "Unassigned"}</option>
        <option value="yes">{ru ? "С ответственным" : "Assigned"}</option>
      </select>
      </details>
      {!rows.length && <p>{ru ? "Нет подходящих обращений" : "No matching tickets"}</p>}
      <div className="s4r6-list r6-list">
      {rows.map(t => {
        const operations = Array.isArray(t.diagnostic_operations)
          ? t.diagnostic_operations.filter(op => typeof op === "string" && op.trim()) : [];
        const linked = t.author_subject_id !== viewer && Array.isArray(t.diagnostic_operations)
          ? t.linked_diagnostics?.filter(d => d.visibility === "OP_REDACTED") ?? [] : [];
        const canLink = t.author_subject_id !== viewer && t.state !== "CLOSED" && operations.length > 0;
        const basis = t.review_basis;
        const review = draft?.id === t.ticket_id ? draft : undefined;
        const options = page.assignees.filter(id => id !== t.assignee_id && id !== t.author_subject_id);
        const expanded = expandedId === t.ticket_id;
        const modes: [string, string][] = [];
        if (t.author_subject_id !== viewer && t.can_reply) modes.push(["PUBLIC", ru ? "Ответить" : "Reply"]);
        if (t.author_subject_id !== viewer && t.can_note) modes.push(["INTERNAL", ru ? "Заметка" : "Note"]);
        if (t.state === "CLOSED" ? t.can_reopen : t.can_close)
          modes.push(["outcome", t.state === "CLOSED" ? text.reopen : (ru ? "Закрыть" : "Close")]);
        const current = modes.find(([mode]) => editor?.ticket === t.ticket_id && editor.mode === mode)?.[0] ?? modes[0]?.[0];
        const outcome = draftKey(t, "outcome");
        return <details className="s4-item s461-thread" key={t.ticket_id} open={expanded} style={{minWidth:0}}>
          <summary style={{cursor:"pointer", paddingBlock:12}} onClick={event => {
            event.preventDefault();
            setExpandedId(expanded ? undefined : t.ticket_id);
          }}>
            <strong>{t.subject_title}</strong><br />
            <small>{t.kind === "COMPLAINT" ? (ru ? "Жалоба" : "Complaint")
              : t.kind === "APPEAL" ? (ru ? "Апелляция" : "Appeal") : (ru ? "Вопрос" : "Question")}
              {" · "}{text.states.get(t.state) ?? text.unknown} · {" "}
              {t.assignee_id ? staffLabel(t.assignee_id) : (ru ? "Не назначен" : "Unassigned")}</small>
            <br /><time>{formatTime(t.updated_at, locale, zone)}</time>
          </summary>
          <small>{ru ? "Создано" : "Created"} · {formatTime(t.created_at, locale, zone)}</small>
          {t.escalated_queue_id === "ESCALATED" && <p>{ru ? "Вторая линия проекта" : "Project second line"}</p>}
          <p><strong>{ru ? "Автор" : "From"} · {staffLabel(t.author_subject_id)}</strong></p>
          <p data-message="customer" style={{whiteSpace:"pre-wrap"}}>{t.body}</p>
          {t.messages.some(m => m.visibility === "PUBLIC" ||
            (m.visibility === "INTERNAL" && t.author_subject_id !== viewer)) &&
            <h4>{ru ? "Переписка" : "Conversation"}</h4>}
          {t.messages.filter(m => m.visibility === "PUBLIC" ||
            (m.visibility === "INTERNAL" && t.author_subject_id !== viewer)).map(m =>
            <p key={m.message_id} data-message={m.visibility === "INTERNAL" ? "note" :
              m.author_subject_id === t.author_subject_id ? "customer" : "staff"} style={{whiteSpace:"pre-wrap"}}>
              <small>{m.author_subject_id === viewer ? (ru ? "Вы" : "You")
                : m.author_subject_id === t.author_subject_id ? (ru ? "Автор обращения" : "Requester")
                : (ru ? "Сотрудник" : "Staff")} · {formatTime(m.created_at, locale, zone)}</small><br />
              <strong>{m.visibility === "INTERNAL" ? (ru ? "Только команде" : "Team only") :
                (ru ? "Видно автору" : "Visible to author")}</strong> · {m.body}
            </p>)}
          {t.state === "CLOSED" && <p data-message="event">{ru ? "Итог" : "Outcome"} · {t.resolution_note}</p>}
          {modes.length > 0 && <div className="r4-tabs row-wrap">
            {modes.map(([mode,label]) => <button type="button" key={mode} aria-pressed={current === mode}
              onClick={() => choose({ticket:t.ticket_id, mode})}>{label}</button>)}
          </div>}
          {t.author_subject_id !== viewer && (["PUBLIC","INTERNAL"] as const).map(visibility => {
            if (visibility !== current) return null;
            const key = draftKey(t,visibility);
            const note = visibility === "INTERNAL";
            if ((note ? t.can_note : t.can_reply) !== true) return null;
            const label = note ? (ru ? "Внутренняя заметка" : "Internal note")
              : (ru ? "Ответ автору" : "Public reply");
            return <form key={visibility} className="s461-editor" data-visibility={visibility}
              onSubmit={e => {
              e.preventDefault();
              const body = String(new FormData(e.currentTarget).get("body") ?? "").trim();
              if (body) void refresh(t, {kind:"reply", visibility, body});
            }}>
              <ReplyField label={label} internal={note} recipient={note ? (ru ? "Команда проекта" : "Project team") : staffLabel(t.author_subject_id)}
                name="body" disabled={disabled} required maxLength={2048} value={texts[key] ?? ""}
                onChange={value => setTexts(prev => ({...prev,[key]:value}))} />
              <button className={note ? "r4-secondary" : "r6-primary"} disabled={disabled}>{note
                ? (ru ? "Сохранить только для команды" : "Save for team only")
                : (ru ? "Ответить автору" : "Reply to author")}</button>
            </form>;
          })}
          {current === "outcome" && ((t.state === "CLOSED" && t.can_reopen === true) ||
            (t.state !== "CLOSED" && t.can_close === true)) &&
            <form onSubmit={event => {
              event.preventDefault();
              const value = String(new FormData(event.currentTarget).get("outcome") ?? "").trim();
              if (value && t.state !== "CLOSED" && !window.confirm((ru ? "Закрыть обращение и показать автору итог? " :
                "Close the ticket and share the outcome with the author? ") + t.subject_title)) return;
              if (value) void refresh(t, t.state === "CLOSED"
                ? {kind:"reopen", body:value} : {kind:"close", note:value});
            }}>
              <label>{t.state === "CLOSED" ? text.whyReopen :
                (ru ? "Итог для автора обращения" : "Outcome for the author")}
                <textarea name="outcome" value={texts[outcome] ?? ""} onChange={e => setTexts({...texts,[outcome]:e.target.value})} style={field} disabled={disabled} required maxLength={2048} />
              </label>
              <button className="r4-danger" disabled={disabled}>{t.state === "CLOSED" ? text.reopen :
                (ru ? "Сохранить итог и закрыть" : "Save outcome and close")}</button>
            </form>}
          {appealResult(t, ru)}
          {(linked.length > 0 || canLink) &&
            <details className="r4-section">
              <summary>{ru ? "Диагностика обращения" : "Ticket diagnostics"}</summary>
              {linked.map(d => <p key={d.operation_id}>
                {ru ? "Связанная операция" : "Linked operation"} · {d.operation_id}
              </p>)}
              {canLink && <form className="r4-form" onSubmit={event => {
              event.preventDefault();
              const operation = String(new FormData(event.currentTarget).get("operation"));
              if (operations.includes(operation)) void refresh(t, {kind:"link", operation});
            }}>
              <label>{ru ? "Операция диагностики" : "Diagnostic operation"}
                <select style={field} required defaultValue="" name="operation" disabled={disabled}>
                  <option value="" disabled>{ru ? "Выберите операцию" : "Choose an operation"}</option>
                  {operations.map(op => <option value={op} key={op}>{op}</option>)}
                </select>
              </label>
              <button className="at-link" disabled={disabled}>{ru ? "Связать диагностику с обращением" : "Link diagnostic"}</button>
            </form>}
            </details>}
          {t.can_review === true && t.kind === "APPEAL" && t.restriction_id && !t.appeal_decision &&
            t.assignee_id === viewer && t.author_subject_id !== viewer &&
            ["OPEN","ASSIGNED","REOPENED"].includes(t.state) && basis?.restriction_id === t.restriction_id &&
            <form onSubmit={event => {
              event.preventDefault();
              const fields = new FormData(event.currentTarget);
              const decision = fields.get("decision");
              const reason = String(fields.get("reason") ?? "").trim();
              if (reason && (decision === "UPHOLD" || decision === "REDUCE" || decision === "OVERTURN"))
                void refresh(t, {kind:"review", decision, reason});
            }}>
              <h4>{ru ? "Рассмотреть апелляцию" : "Review appeal"}</h4>
              <p>{ru ? "Ограничение" : "Restriction"} · {basis.kind} · {basis.resource_id}</p>
              <p>{ru ? "Основание ограничения" : "Restriction reason"} · {basis.reason_code}</p>
              <p>{ru ? "Решение сохранится в обращении. Действующая мера останется без изменений." :
                "The decision is recorded on the ticket. The current measure remains unchanged."}</p>
              <label>{ru ? "Решение по апелляции" : "Appeal decision"}
                <select name="decision" style={field} required defaultValue={review?.decision ?? ""} disabled={disabled}>
                  <option value="" disabled>{ru ? "Выберите решение" : "Select a decision"}</option>
                  <option value="UPHOLD">{ru ? "Оставить меру в силе" : "Uphold"}</option>
                  <option value="REDUCE">{ru ? "Смягчить меру" : "Reduce"}</option>
                  <option value="OVERTURN">{ru ? "Отменить меру" : "Overturn"}</option>
                </select>
              </label>
              <label>{ru ? "Основание решения" : "Decision reason"}
                <input name="reason" defaultValue={review?.reason ?? ""} required maxLength={64} style={field} disabled={disabled} />
              </label>
              <button className="at-link" disabled={disabled}>{ru ? "Сохранить решение" : "Save decision"}</button>
            </form>}
          {t.author_subject_id !== viewer && t.escalation_target === "ESCALATED" && !t.escalated_queue_id &&
            <details className="r4-section">
              <summary>{ru ? "Передать на вторую линию" : "Escalate ticket"}</summary>
            <form className="r4-form" onSubmit={e => {
              e.preventDefault();
              const data = new FormData(e.currentTarget);
              if (data.get("target") === t.escalation_target && t.escalation_target &&
                  window.confirm((ru ? "Передать обращение на вторую линию и снять назначение? " :
                    "Transfer to second-line support and clear the assignee? ") + t.subject_title))
                void refresh(t, {kind:"escalate", target:t.escalation_target, reason:String(data.get("reason"))});
            }}>
              <label>{ru ? "Очередь проекта для передачи" : "Project destination"}
                <select name="target" style={field} required defaultValue="" disabled={disabled}>
                  <option value="" disabled>{ru ? "Выберите очередь" : "Choose queue"}</option>
                  <option value={t.escalation_target}>{ru ? "Вторая линия проекта" : "Project second line"}</option>
                </select>
              </label>
              <label>{ru ? "Причина передачи" : "Transfer reason"}
                <select name="reason" style={field} required defaultValue="" disabled={disabled}>
                  <option value="" disabled>{ru ? "Выберите причину" : "Choose reason"}</option>
                  <option value="COMPLEX_PERMISSION_CHECK">{ru ? "Проверка прав" : "Permission check"}</option>
                  <option value="TIER2_ESCALATION">{ru ? "Нужен специалист" : "Specialist required"}</option>
                </select>
              </label>
              <button className="at-link" disabled={disabled}>{ru ? "Передать и снять назначение" : "Transfer and unassign"}</button>
            </form>
            </details>}
          {["OPEN","REOPENED"].includes(t.state) && !t.assignee_id && options.includes(viewer) &&
            t.author_subject_id !== viewer &&
            <button className="at-link" type="button" disabled={disabled || pending}
              onClick={() => void refresh(t, {kind:"assign", subject:viewer})}>
              {ru ? "Взять в работу" : "Assign to me"}
            </button>}
          {["OPEN","REOPENED","ASSIGNED"].includes(t.state) &&
            (options.length ? <details className="r4-section">
              <summary>{ru ? "Ответственный сотрудник" : "Assigned staff"}</summary>
              <form className="r4-form" onSubmit={e => {
              e.preventDefault();
              const id = String(new FormData(e.currentTarget).get("staff"));
              if (options.includes(id) && (!t.assignee_id || window.confirm(
                (ru ? "Сменить ответственного за обращение «" : "Reassign ticket “") + t.subject_title +
                (ru ? "» на " : "” to ") + staffLabel(id) + "?"))) void refresh(t, {kind:"assign", subject:id});
            }}>
              <select name="staff" style={field} required defaultValue="" disabled={disabled}
                aria-label={ru ? "Выберите сотрудника" : "Choose staff"}>
                <option value="" disabled>{ru ? "Выберите сотрудника" : "Choose staff"}</option>
                {options.map(id => <option key={id} value={id}>{staffLabel(id)}</option>)}
              </select>
              <button className="at-link" disabled={disabled} data-testid="ticket-assign-btn">
                {t.assignee_id ? (ru ? "Сменить ответственного" : "Reassign") : (ru ? "Назначить" : "Assign")}
              </button>
            </form></details> : page.assignees.includes(t.author_subject_id) && !t.assignee_id
              ? <p>{ru ? "Для ответа нужен другой сотрудник." : "Another staff member is needed to reply."}</p>
              : <p>{ru ? "Нет доступных кандидатов" : "No eligible candidates"}</p>)}
        </details>;
      })}
      </div>
    </>}
  </section>;
}

const russianWeekdays = new Map([
  ["Mo", "Пн"], ["Tu", "Вт"], ["We", "Ср"], ["Th", "Чт"],
  ["Fr", "Пт"], ["Sa", "Сб"], ["Su", "Вс"],
]);

function scheduleLabel(label: string, ru: boolean) {
  if (!ru) return label;
  const match = /^([A-Za-z,]+) (\d{2}:\d{2}–\d{2}:\d{2})$/.exec(label);
  if (!match) return label;
  const days = match[1].split(",").map(day => russianWeekdays.get(day));
  if (days.includes(undefined)) return label;
  const names = match[1] === "Mo,Tu,We,Th,Fr" ? "Пн–Пт" : days.join(", ");
  return `${names} ${match[2]}`;
}

type ProjectHours = SupportHoursWire & {
  days?: number;
  start?: string;
  end?: string;
  policy_version?: number;
  window_state?: "OPEN" | "CLOSED" | "UNAVAILABLE";
  next_window_start?: number | null;
};

const zones = Array.from({length: 105}, (_, i) => {
  const n = (i - 48) * 15;
  const pad = (v: number) => String(v).padStart(2, "0");
  return `UTC${n < 0 ? "-" : "+"}${pad(Math.floor(Math.abs(n) / 60))}:${pad(Math.abs(n) % 60)}`;
});

function HoursEditor({defaultTimezone, hours, ru, disabled, save}: {
  defaultTimezone?: string;
  hours?: ProjectHours;
  ru: boolean;
  disabled: boolean;
  save: (input: Record<string, unknown>) => void;
}) {
  const [days, setDays] = useState(hours?.days ?? 31);
  const [start, setStart] = useState(hours?.start ?? "07:00");
  const [end, setEnd] = useState(hours?.end ?? "15:00");
  const labels = ru ? "Пн Вт Ср Чт Пт Сб Вс" : "Mon Tue Wed Thu Fri Sat Sun";
  return <form onSubmit={event => {
    event.preventDefault();
    const timezone = new FormData(event.currentTarget).get("zone");
    save({days, start, end, timezone, owner_on_duty: true});
  }}>
    <fieldset disabled={disabled} style={{minWidth: 0, display: "grid", gap: 10}}>
      <legend>{ru ? "Часы поддержки проекта" : "Project support hours"}</legend>
      <div style={{display:"flex", flexWrap:"wrap", gap:10}}>
        {labels.split(" ").map((label, i) => <label key={i}>
          <input type="checkbox" checked={Boolean(days & (1 << i))}
            onChange={() => setDays(days ^ (1 << i))} /> {label}
        </label>)}
      </div>
      <label>{ru ? "Начало" : "Start"} <input required type="time" value={start} onChange={e => setStart(e.target.value)} /></label>
      <label>{ru ? "Конец" : "End"} <input required type="time" value={end} onChange={e => setEnd(e.target.value)} /></label>
      <label>{ru ? "Часовой пояс (фиксированный)" : "Time zone (fixed)"}
        <select name="zone" defaultValue={hours ? hours.timezone : defaultTimezone && zones.includes(defaultTimezone) ? defaultTimezone : "UTC+00:00"}>
          {hours && !zones.includes(hours.timezone) && <option value={hours.timezone}>{hours.timezone}</option>}
          {zones.map(zone => <option key={zone}>{zone}</option>)}
        </select>
      </label>
      <label><input required type="checkbox" /> {ru ? "Я дежурю в эти часы" : "I cover these hours"}</label>
      {(!days || start >= end) && <span>{ru ? "Выберите дни и интервал в пределах суток" : "Choose days and a same-day interval"}</span>}
      <button className="at-link" disabled={!days || !start || start >= end}>{ru ? "Сохранить график" : "Save hours"}</button>
    </fieldset>
  </form>;
}

function SupportSchedule({zone, defaultTimezone, tenant, community, disabled, editable}: {
  zone: SupportZone;
  defaultTimezone?: string;
  editable: boolean;
  tenant: string;
  community: string;
  disabled: boolean;
}) {
  const ru = useI18n().locale === "ru";
  const [state, setState] = useState<"idle" | "loading" | "missing" | "failed" | ProjectHours>("idle");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState(false);
  const request = useRef<AbortController | null>(null);
  useEffect(() => () => request.current?.abort(), []);

  async function read() {
    if (disabled || request.current) return;
    const controller = new AbortController();
    request.current = controller;
    setError(false);
    setState("loading");
    try {
      // The portal summary may contain defaults. Only use an explicit schedule.
      const {result} = await getSupportAvailability(tenant, community, controller.signal);
      if (controller.signal.aborted) return;
      if (result.community_id !== community || typeof result.available_now !== "boolean" ||
          typeof result.schedule_label !== "string" || !result.schedule_label.trim() ||
          typeof result.timezone !== "string" || !result.timezone.trim() ||
          !Number.isSafeInteger(result.response_sla_minutes) || result.response_sla_minutes < 0 ||
          typeof result.non_urgent_notice !== "string") {
        setState("failed");
        return;
      }
      setState(result);
    } catch (err) {
      if (!controller.signal.aborted) {
        setState(isApiError(err) && err.httpStatus === 404 && err.code === "NOT_FOUND"
          ? "missing" : "failed");
      }
    } finally {
      request.current = null;
    }
  }

  const hours = typeof state === "object" ? state : undefined;
  async function save(input: Record<string, unknown>) {
    if (request.current || disabled || !editable) return;
    const controller = new AbortController();
    request.current = controller;
    setSaving(true);
    try {
      const {result} = await callContract<{community_id:string; policy_version:number}>(
        "FT.support.schedule.v1", {
          request_id: newRequestId("req-hours"), scope: {kind:"TENANT", tenant_id:tenant},
          idempotency_key: newIdempotencyKey("idem-hours"), expected_version: hours?.policy_version ?? 0,
          input: {...input, community_id:community},
        }, {mutation:true, signal:controller.signal});
      if (result.community_id !== community || !Number.isSafeInteger(result.policy_version) ||
          result.policy_version <= (hours?.policy_version ?? 0)) throw new Error();
    } catch {
      setError(true);
      return;
    } finally {
      request.current = null;
      setSaving(false);
    }
    if (!controller.signal.aborted) await read();
  }

  const label = ru ? "График поддержки" : "Support hours";
  return (
    <section data-s4r6="" className="at-schedule" data-testid="support-schedule" aria-label={label}>
      <button className="at-link" data-testid="support-schedule-open"
        type="button" disabled={disabled || saving || state === "loading"} onClick={() => void read()}>
        {state === "failed" ? (ru ? "Повторить загрузку графика" : "Retry loading hours") : label}
        <span aria-hidden="true">{state === "idle" ? "›" : state === "loading" ? "…" : "↻"}</span>
      </button>
      <div role="status">
        {state === "loading" && <p>{ru ? "Загружаем график…" : "Loading hours…"}</p>}
        {state === "missing" && <p>{ru ? "График не указан." : "No hours have been set."}</p>}
        {state === "failed" && (
          <p>{ru ? "Не удалось получить график. Нажмите ещё раз." : "Could not load hours. Tap again to retry."}</p>
        )}
        {typeof state === "object" && (
          <div className="at-hours">
            <strong>{state.window_state === "UNAVAILABLE" ? (ru ? "Часы поддержки уточняются" : "Hours unconfirmed")
              : state.window_state === "OPEN" ? (ru ? "Сейчас рабочее время" : "Within support hours")
              : state.available_now
              ? (ru ? "Сейчас на связи" : "Available now")
              : (ru ? "Сейчас вне рабочего времени" : "Outside support hours")}</strong>
            <p>{scheduleLabel(state.schedule_label, ru)} · {state.timezone}</p>
            {state.window_state === "CLOSED" && typeof state.next_window_start === "number" &&
              <p>{ru ? "Следующее открытие" : "Next opening"} · {formatTime(state.next_window_start, ru ? "ru" : "en", zone)}</p>}
            {state.response_sla_minutes > 0 && <p>{ru ? "Срок ответа" : "Response time"} · {state.response_sla_minutes} {ru ? "мин" : "min"}</p>}
            {state.non_urgent_notice && <p>{state.non_urgent_notice}</p>}
          </div>
        )}
      </div>
      {error && <p role="alert">{ru ? "Сохранение не подтверждено. Обновите график." : "Save unconfirmed. Reload hours."}</p>}
      {editable && (state === "missing" || hours) &&
        <HoursEditor defaultTimezone={defaultTimezone} hours={hours} ru={ru} disabled={disabled || saving || error} save={save} />}
    </section>
  );
}

function SupportWorkspace(props: SupportProps & { communityId?: string; projectName?: string }) {
  const [area, setArea] = useState<"mine" | "queue" | "hours">("mine");
  const [advanced, setAdvanced] = useState(false);
  const [composing, setComposing] = useState(!!props.composeFor);
  const [historyState, filterHistory] = useState("");
  const editorRef = useRef<HTMLFormElement>(null);
  const origin = useRef<{y:number; button:HTMLButtonElement} | null>(null);
  const direct = useRef(!!props.composeFor);
  const [title, setTitle] = useState("");
  const [body, setBody] = useState("");
  const [restriction, setRestriction] = useState("");
  const [category, setCategory] = useState<TicketKind | "COMPLAINT">("GENERAL");
  const createIntent = useRef<{payload:string; key:string} | null>(null);
  const [replies, setReplies] = useState<Record<string, string>>({});
  const { locale, activeTenantId, permittedActions } = props;
  const { translateErrorCode } = useI18n();
  const copy = PORTAL_COPY[locale];
  const text = personalCopy[locale];
  const { announce } = useLiveAnnouncer();

  const [phase, setPhase] = useState<LoadPhase>("LOADING");
  const [projection, setProjection] = useState<PortalProjectionResult | null>(null);
  const zone = supportZone(props.userTimezone, projection?.support_default_timezone ?? props.defaultTimezone);
  const [loadError, setLoadError] = useState<ApiError | null>(null);
  const [selectedTicketId, setSelectedTicketId] = useState<string>("");
  const [lastDiagnostics, setLastDiagnostics] =
    useState<OpDiagnosticsReadResult | null>(null);

  const [writing, setWriting] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const busy = writing || refreshing;
  const [feedback, setFeedback] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const selectedTicketRef = useRef<string>("");
  const conversation = useRef<HTMLHeadingElement>(null);
  const [revealTicket, setRevealTicket] = useState("");
  // Only explicit navigation requests focus, including reselecting the same row.
  useLayoutEffect(() => {
    if (!revealTicket) return;
    setRevealTicket("");
    if (conversation.current?.dataset.ticketId !== revealTicket) return;
    conversation.current.focus({ preventScroll: true });
    conversation.current.scrollIntoView({ block: "start", behavior: "instant" });
  }, [revealTicket]);
  useLayoutEffect(() => {
    if (phase !== "READY" && phase !== "OFFLINE_LIMITED") return;
    if (area !== "mine" || advanced) return;
    if (composing && editorRef.current) {
      editorRef.current.scrollIntoView({block:"start",behavior:"instant"});
      return;
    }
    if (selectedTicketId || composing || !origin.current) return;
    const place = origin.current;
    origin.current = null;
    const frame = requestAnimationFrame(() => {
      if (place.button.isConnected) place.button.focus({preventScroll:true});
      window.scrollTo({top:place.y,behavior:"instant"});
    });
    return () => cancelAnimationFrame(frame);
  }, [phase, area, advanced, composing, selectedTicketId]);
  const prevTenantRef = useRef<string>(activeTenantId);
  const loadedAnnouncementRef = useRef(copy.announcements.supportLoaded);
  loadedAnnouncementRef.current = copy.announcements.supportLoaded;

  // Clear transient banners on locale switch so RU text never leaks into EN.
  useEffect(() => {
    setFeedback(null);
    setError(null);
  }, [locale]);

  useEffect(() => {
    if (prevTenantRef.current !== activeTenantId) {
      prevTenantRef.current = activeTenantId;
      selectedTicketRef.current = "";
      setSelectedTicketId("");
      setLastDiagnostics(null);
      setFeedback(null);
      setError(null);
    }
  }, [activeTenantId]);

  const mapActionError = useCallback(
    (err: unknown): string => {
      if (!isApiError(err)) {
        return copy.errors.genericActionError;
      }
      if (err.offline || err.code === "NETWORK_OFFLINE") {
        return copy.errors.offlineReadOnly;
      }
      return mapPortalErrorCode(err.code, copy, translateErrorCode);
    },
    [copy, translateErrorCode],
  );

  const projectionGeneration = useRef(0);
  const loadWorkspace = useCallback(
    async (opts?: {
      readonly preferredTicketId?: string | null;
      readonly revealOnRefresh?: boolean;
      readonly silent?: boolean;
      readonly signal?: AbortSignal;
    }) => {
      const generation = ++projectionGeneration.current;
      if (!opts?.silent) {
        setPhase("LOADING");
        setLoadError(null);
      }

      try {
        const env = await fetchPortalProjection(activeTenantId, {
          communityId: props.communityId,
          signal: opts?.signal,
        });
        if (opts?.signal?.aborted || generation !== projectionGeneration.current) {
          return;
        }
        const data = env.result;
        if (props.communityId && (data.community_id !== props.communityId ||
          data.tenant_id !== activeTenantId || data.subject_id !== props.subjectId)) {
          setProjection(null);
          setPhase("FORBIDDEN");
          return;
        }
        setProjection(data);

        const candidateId =
          opts?.preferredTicketId ?? selectedTicketRef.current;
        const found = candidateId
          ? data.tickets.find((t) => t.ticket_id === candidateId)
          : undefined;
        const nextTicketId = found
          ? found.ticket_id
          : props.communityId ? "" : (data.tickets[0]?.ticket_id ?? "");
        selectedTicketRef.current = nextTicketId;
        setSelectedTicketId(nextTicketId);
        if (opts?.revealOnRefresh && found) setRevealTicket(nextTicketId);

        setPhase("READY");
        if (!opts?.silent || opts?.revealOnRefresh) {
          announce(loadedAnnouncementRef.current);
        }
      } catch (err) {
        if (opts?.signal?.aborted || generation !== projectionGeneration.current) {
          return;
        }
        if (isApiError(err)) {
          setLoadError(err);
          if (
            err.httpStatus === 403 ||
            err.httpStatus === 404 ||
            err.code === "FORBIDDEN" ||
            err.code === "UNAUTHORIZED"
          ) {
            setPhase("FORBIDDEN");
            return;
          }
          if (err.offline || err.code === "NETWORK_OFFLINE") {
            setPhase("OFFLINE_LIMITED");
            return;
          }
        } else {
          setLoadError({
            code: "INVALID_REQUEST",
            retryable: true,
          });
        }
        setPhase("ERROR");
      }
    },
    [activeTenantId, announce, props.communityId, props.subjectId],
  );

  useEffect(() => {
    const controller = new AbortController();
    void loadWorkspace({ signal: controller.signal });
    return () => {
      controller.abort();
    };
  }, [loadWorkspace]);

  // On webview resume discard the previous queue and recheck the projection.
  useEffect(() => {
    if (!props.communityId) return;
    let resume: AbortController | undefined;
    function visibility() {
      resume?.abort();
      if (document.hidden) {
        ++projectionGeneration.current;
        setProjection(null);
        setPhase("LOADING");
      } else {
        resume = new AbortController();
        void loadWorkspace({signal:resume.signal});
      }
    }
    document.addEventListener("visibilitychange", visibility);
    return () => {
      resume?.abort();
      document.removeEventListener("visibilitychange", visibility);
    };
  }, [props.communityId, loadWorkspace]);

  const effectivePermitted = useMemo(() => {
    const set = new Set<string>(props.communityId && projection ? [] : permittedActions);
    if (projection) {
      for (const action of projection.permitted_actions) {
        set.add(action);
      }
    }
    return set;
  }, [permittedActions, projection, props.communityId]);

  const isTeam =
    (!!props.openProjects && effectivePermitted.has("portal.support.team")) ||
    effectivePermitted.has("portal.support.manage") ||
    effectivePermitted.has("support.ticket.manage") ||
    effectivePermitted.has("portal.support.appeal_review") ||
    effectivePermitted.has("moderation.case.act");

  const canAppeal =
    (!!props.openProjects && effectivePermitted.has("portal.support.appeal")) ||
    effectivePermitted.has("portal.support.appeal_review") ||
    effectivePermitted.has("support.appeal.review") ||
    isTeam;

  const isOpEligible =
    Boolean(projection?.op_eligible) ||
    effectivePermitted.has("portal.op.read") ||
    effectivePermitted.has("portal.op.case") ||
    effectivePermitted.has("portal.op.jit_authorize");

  const isOffline = phase === "OFFLINE_LIMITED";

  const diagnosticsList = useMemo(() => {
    if (!projection) {
      return [];
    }
    return projection.diagnostic_refs.length > 0
      ? projection.diagnostic_refs
      : projection.redacted_diagnostics;
  }, [projection]);

  const ticketVersionFor = useCallback(
    (ticketId: string): number => {
      const found = projection?.tickets.find((t) => t.ticket_id === ticketId);
      return Math.max(1, found?.version ?? 1);
    },
    [projection],
  );

  const runAction = useCallback(
    async (
      fn: () => Promise<{ preferredTicketId?: string | null; message: string }>,
      opts?: { readonly clearDiagnosticsOnError?: boolean },
    ) => {
      if (isOffline) {
        setError(copy.errors.offlineReadOnly);
        return;
      }
      if (busy) {
        return;
      }
      setWriting(true);
      setFeedback(null);
      setError(null);
      try {
        const outcome = await fn();
        setFeedback(outcome.message);
        await loadWorkspace({
          preferredTicketId: outcome.preferredTicketId,
          silent: true,
        });
      } catch (err) {
        if (opts?.clearDiagnosticsOnError) {
          setLastDiagnostics(null);
        }
        const conflict =
          isApiError(err) &&
          (isVersionConflictCode(err.code) ||
            err.code === "TICKET_VERSION_CONFLICT" ||
            err.httpStatus === 409);
        if (conflict) {
          await loadWorkspace({ silent: true });
        }
        setError(
          props.communityId
            ? conflict
              ? text.conflict
              : isApiError(err) && err.httpStatus === 403
                ? text.denied
                : text.unconfirmed
            : mapActionError(err),
        );
      } finally {
        setWriting(false);
      }
    },
    [busy, props.communityId, text, copy.errors.offlineReadOnly, isOffline, loadWorkspace, mapActionError],
  );

  const handleSelectTicket = useCallback((ticketId: string) => {
    selectedTicketRef.current = ticketId;
    setSelectedTicketId(ticketId);
  }, []);

  const handleCreateTicket = useCallback(
    (p: {
      communityId: string;
      kind: TicketKind | "COMPLAINT";
      subjectTitle: string;
      body: string;
      restrictionId?: string | null;
    }) => {
      void runAction(async () => {
        const communityId = props.communityId || p.communityId;
        if (!projection || communityId !== projection.community_id || !communityId) throw new Error();
        const expectedVersion = Math.max(1, projection.state_version);
        const payload = JSON.stringify([activeTenantId, communityId, p, expectedVersion]);
        if (createIntent.current?.payload !== payload)
          createIntent.current = {payload, key:newIdempotencyKey("idem-tkt-create")};
        const idempotencyKey = createIntent.current.key;
        const res = p.kind === "COMPLAINT"
          ? await callContract<{ticket:SupportTicketWire}>("CR-11.ticket.create.v1", {
              request_id:newRequestId("req-tkt-create"), scope:{kind:"TENANT", tenant_id:activeTenantId},
              expected_version:expectedVersion, idempotency_key:idempotencyKey,
              input:{community_id:communityId, kind:p.kind, subject_title:p.subjectTitle, body:p.body},
            }, {mutation:true})
          : await createSupportTicket(activeTenantId, {...p, communityId, kind:p.kind, expectedVersion, idempotencyKey});
        const created = res.result.ticket;
        if (!created.ticket_id || created.author_subject_id !== props.subjectId ||
            created.tenant_id !== activeTenantId || created.community_id !== communityId ||
            created.kind !== p.kind || created.state !== "OPEN" ||
            (created.restriction_id ?? null) !== (p.restrictionId ?? null)) throw new Error();
        createIntent.current = null;
        direct.current = false;
        filterHistory("");
        setCategory("GENERAL");
        setComposing(false);
        setBody("");
        setTitle("");
        setRestriction("");
        const newId = res.result.ticket.ticket_id;
        selectedTicketRef.current = newId;
        setSelectedTicketId(newId);
        return {
          preferredTicketId: newId,
          message: copy.support.ticketCreated,
        };
      });
    },
    [activeTenantId, props.communityId, props.subjectId, copy.support.ticketCreated, projection, runAction],
  );

  const handleReplyTicket = useCallback(
    (ticketId: string, body: string, visibility: TicketMessageVisibility) => {
      void runAction(async () => {
        await replySupportTicket(activeTenantId, {
          ticketId,
          body,
          visibility,
          expectedVersion: ticketVersionFor(ticketId),
        });
        setReplies((previous) => ({ ...previous, [ticketId]: "" }));
        return {
          preferredTicketId: ticketId,
          message: copy.support.ticketReplied,
        };
      });
    },
    [activeTenantId, copy.support.ticketReplied, runAction, ticketVersionFor],
  );

  const handleCloseTicket = useCallback(
    (ticketId: string, resolutionNote: string) => {
      void runAction(async () => {
        if (!resolutionNote.trim() || resolutionNote === "Resolved in support workspace") throw new Error();
        const {result} = await closeSupportTicket(activeTenantId, {
          ticketId,
          resolutionNote,
          expectedVersion: ticketVersionFor(ticketId),
        });
        if (result.ticket.ticket_id !== ticketId || result.ticket.tenant_id !== activeTenantId ||
            result.ticket.state !== "CLOSED" || result.ticket.resolution_note !== resolutionNote.trim() ||
            result.ticket.version !== ticketVersionFor(ticketId) + 1) throw new Error();
        return {
          preferredTicketId: ticketId,
          message: copy.support.ticketClosed,
        };
      });
    },
    [activeTenantId, copy.support.ticketClosed, runAction, ticketVersionFor],
  );

  const handleReopenTicket = useCallback(
    (ticketId: string, body: string) => {
      void runAction(async () => {
        const before = projection?.tickets.find(t => t.ticket_id === ticketId);
        if (!before || before.state !== "CLOSED" || !body.trim() || body === "Reopen requested") throw new Error();
        const {result} = await reopenSupportTicket(activeTenantId, {
          ticketId,
          body,
          expectedVersion: ticketVersionFor(ticketId),
        });
        if (!reopened(result.ticket, before, props.subjectId, body.trim())) throw new Error();
        setReplies((previous) => ({ ...previous, [ticketId]: "" }));
        return {
          preferredTicketId: ticketId,
          message: copy.support.ticketReopened,
        };
      });
    },
    [activeTenantId, copy.support.ticketReopened, runAction, ticketVersionFor, projection, props.subjectId],
  );

  const handleReviewAppeal = useCallback(
    (ticketId: string, decision: AppealDecision, reasonCode: string) => {
      void runAction(async () => {
        await reviewSupportAppeal(activeTenantId, {
          ticketId,
          decision,
          reasonCode,
          expectedVersion: ticketVersionFor(ticketId),
        });
        return {
          preferredTicketId: ticketId,
          message: copy.support.appealReviewed,
        };
      });
    },
    [activeTenantId, copy.support.appealReviewed, runAction, ticketVersionFor],
  );

  const handleLinkDiagnostic = useCallback(
    (ticketId: string, operationId: string) => {
      void runAction(async () => {
        await linkTicketDiagnostic(activeTenantId, {
          ticketId,
          operationId,
          expectedVersion: ticketVersionFor(ticketId),
        });
        return {
          preferredTicketId: ticketId,
          message: copy.support.diagnosticLinked,
        };
      });
    },
    [activeTenantId, copy.support.diagnosticLinked, runAction, ticketVersionFor],
  );

  const handleOpenOpCase = useCallback(
    (
      ticketId: string,
      reason: string,
      targetResourceId: string,
      durationSeconds: number,
    ) => {
      void runAction(async () => {
        await openOpCase(activeTenantId, {
          ticketId,
          reason,
          targetResourceId,
          durationSeconds,
          expectedVersion: Math.max(1, projection?.state_version ?? 1),
        });
        return {
          preferredTicketId: ticketId,
          message: copy.support.opCaseOpened,
        };
      });
    },
    [activeTenantId, copy.support.opCaseOpened, projection, runAction],
  );

  const handleRequestJit = useCallback(
    (
      caseId: string,
      expectedCaseVersion: number,
      actions: readonly string[],
      durationSeconds: number,
    ) => {
      void runAction(async () => {
        await requestOpJit(activeTenantId, {
          caseId,
          expectedCaseVersion: Math.max(1, expectedCaseVersion),
          actions,
          durationSeconds,
        });
        return {
          message: copy.support.opJitRequested,
        };
      });
    },
    [activeTenantId, copy.support.opJitRequested, runAction],
  );

  const handleDecideJit = useCallback(
    (jitId: string, expectedVersion: number, decision: OpJitDecision) => {
      void runAction(async () => {
        await decideOpJit(activeTenantId, {
          jitId,
          expectedVersion: Math.max(1, expectedVersion),
          decision,
        });
        return {
          message: copy.support.opJitDecided,
        };
      });
    },
    [activeTenantId, copy.support.opJitDecided, runAction],
  );

  const handleReadDiagnostics = useCallback(
    (caseId: string, jitGrantId: string, operationId: string) => {
      void runAction(
        async () => {
          const res = await readOpCaseDiagnostics(activeTenantId, {
            operatorCaseId: caseId,
            jitGrantId,
            operationId,
          });
          setLastDiagnostics(res.result);
          return {
            message: copy.support.opDiagnosticsRead,
          };
        },
        { clearDiagnosticsOnError: true },
      );
    },
    [activeTenantId, copy.support.opDiagnosticsRead, runAction],
  );

  const handleRevokeJit = useCallback(
    (
      jitId: string,
      expectedVersion: number,
      closeCase: boolean,
      reason: string,
    ) => {
      void runAction(async () => {
        await revokeOpJit(activeTenantId, {
          jitId,
          expectedVersion: Math.max(1, expectedVersion),
          closeCase,
          reason,
        });
        setLastDiagnostics(null);
        return {
          message: copy.support.opJitRevoked,
        };
      });
    },
    [activeTenantId, copy.support.opJitRevoked, runAction],
  );

  if (props.openProjects && props.composeFor && direct.current &&
      (phase === "FORBIDDEN" || phase === "ERROR" ||
       (phase !== "LOADING" && (!projection || isOffline ||
        !projection.permitted_actions.includes("portal.support.self"))))) {
    return <section className="r6-panel r6-stack">
      <p role="status">{locale === "ru"
        ? "Сейчас отправить обращение в этот проект нельзя."
        : "You cannot send a ticket to this project right now."}</p>
      {phase === "ERROR" && <button type="button" onClick={() => void loadWorkspace()}>
        {locale === "ru" ? "Повторить" : "Retry"}</button>}
      <button type="button" data-r4-back onClick={props.composeFor.onCancel}>
        {locale === "ru" ? "Назад" : "Back"}</button>
    </section>;
  }
  if (props.openProjects && (phase === "FORBIDDEN" || phase === "ERROR")) {
    return <PersonalHelp contacts={props.supportContacts} userTimezone={props.userTimezone} defaultTimezone={props.defaultTimezone} openProjects={props.openProjects}
      retry={phase === "ERROR" ? () => void loadWorkspace() : undefined} />;
  }
  if (props.openProjects && phase === "LOADING") {
    return <p role="status">{text.checking}</p>;
  }
  if (props.openProjects && !projection) {
    return <PersonalHelp contacts={props.supportContacts} userTimezone={props.userTimezone} defaultTimezone={props.defaultTimezone} openProjects={props.openProjects} retry={() => void loadWorkspace()} />;
  }

  const staff = isTeam || canAppeal || isOpEligible;
  const queueAllowed = projection && ("project_queue_available" in projection
    ? projection.project_queue_available === true
    : projection.permitted_actions.includes("portal.support.team") &&
      projection.permitted_actions.includes("portal.support.read"));
  const projectQueue = queueAllowed && projection && !isOpEligible && !isOffline &&
    projection.tenant_id === activeTenantId && projection.subject_id === props.subjectId &&
    projection.community_id &&
    <ProjectQueue active={area === "queue"} zone={zone} viewer={props.subjectId} key={JSON.stringify([props.subjectId, activeTenantId, projection.community_id])}
      tenant={activeTenantId} community={projection.community_id} locale={locale} disabled={busy} />;
  if (props.openProjects && projection && !(staff && advanced)) {
    const hours = !!props.communityId && projection.permitted_actions.includes("portal.support.read");
    const tab = area === "queue" && projectQueue ? "queue" : area === "hours" && hours ? "hours" : "mine";
    const mine = projection.tickets
      .filter(
        (t) =>
          t.tenant_id === activeTenantId &&
          t.community_id === projection.community_id &&
          t.author_subject_id === props.subjectId,
      )
      .sort((a, b) => b.updated_at.localeCompare(a.updated_at));
    const ru = locale === "ru";
    const destination = props.projectName?.trim() ||
      (ru ? "Поддержка выбранного проекта" : "Selected project support");
    const visible = historyState ? mine.filter(t => t.state === historyState) : mine;
    const hasFAQ = activeTenantId.startsWith("ft-project-");
    const ticket =
      mine.find((t) => t.ticket_id === selectedTicketId);
    const restrictions = projection.appealable_restrictions.filter(
      (r) =>
        r.tenant_id === activeTenantId &&
        r.community_id === projection.community_id &&
        r.subject_id === props.subjectId &&
        r.status === "ACTIVE" && Boolean(r.restriction_id) && !r.appeal_ticket_id &&
        !mine.some(t => t.kind === "APPEAL" && t.restriction_id === r.restriction_id),
    );
    const appealId =
      restrictions.find((r) => r.restriction_id === restriction)
        ?.restriction_id ?? "";
    const writable = projection.permitted_actions.includes(
      "portal.support.self",
    );
    const replyAllowed =
      writable || projection.permitted_actions.includes("portal.support.team");
    const reply =
      ticket && Object.hasOwn(replies, ticket.ticket_id)
        ? replies[ticket.ticket_id]
        : "";
    const closed = ticket?.state === "CLOSED";
    const disabled = busy || isOffline;
    const reset = () => {
      setFeedback(null);
      setError(null);
      setComposing(false);
    };
    const openConversation = (id: string) => {
      reset();
      handleSelectTicket(id);
      setRevealTicket(id);
    };
    const refreshHistory = (
      <button type="button" className="r7-icon-action"
        title={text.refresh} aria-label={text.refresh} disabled={busy} onClick={async () => {
        reset();
        const reading = !!ticket && !composing;
        // Keep the personal thread mounted while loading. A staff refresh
        // still discards the previous queue before checking access again.
        const keepThread = reading && !queueAllowed;
        if (keepThread) setRefreshing(true);
        try {
          await loadWorkspace({
            preferredTicketId: ticket?.ticket_id,
            revealOnRefresh: reading,
            silent: keepThread,
          });
        } finally {
          if (keepThread) setRefreshing(false);
        }
      }}>
        ↻
      </button>
    );
    return (
      <section data-s4r6=""
        className="stack-md"
        data-testid="support-view" data-r7-help=""
        style={{
          overflowWrap: "anywhere",
          minWidth: 0,
          width: "100%",
          maxWidth: 760,
          marginInline: "auto",
        }}
      >
        {props.communityId ? <R3Title title={text.support} help={locale === "ru" ? "Здесь обращения в команду выбранного сообщества. Внутренние заметки видит только команда." : "These tickets go to the selected community. Internal notes are visible only to its team."} /> : <h1>{text.support}</h1>}
        <div className="r71-support-nav" role="navigation"
          aria-label={ru ? "Навигация поддержки" : "Support navigation"}>
          <button type="button" disabled={busy} onClick={props.openProjects}>
            <span aria-hidden="true">←</span> {text.projects}
          </button>
          {props.projectName && <bdi>{props.projectName}</bdi>}
        </div>
        {(projectQueue || hours) && <div className="r4-tabs row-wrap">
          <button type="button" aria-pressed={tab === "mine"} onClick={() => setArea("mine")}>{text.mine} · {mine.length}</button>
          {projectQueue && <button type="button" aria-pressed={tab === "queue"} onClick={() => setArea("queue")}>
            {locale === "ru" ? "Очередь проекта" : "Project queue"}</button>}
          {hours && <button type="button" aria-pressed={tab === "hours"} onClick={() => setArea("hours")}>
            {locale === "ru" ? "График" : "Hours"}</button>}
        </div>}
        <div hidden={tab !== "queue"}>{projectQueue}</div>
        <div hidden={tab !== "mine"}>
        <div hidden={!!ticket || (composing && writable)}>
        <div className="r7-s4-bar">
          <h2>{ru ? "Чем помочь?" : "How can we help?"}</h2>
          {hasFAQ && <R7FAQLink en={!ru}/>}
        </div>
        <section data-s4r6="" className="at-box r7-history">
          {writable && !composing && (
            <button type="button" className="r6-primary s461-create"
              disabled={disabled}
              onClick={e => {
                origin.current = {y:window.scrollY,button:e.currentTarget};
                reset();
                setCategory("GENERAL");
                setRestriction("");
                setComposing(true);
              }}
            >
              {ru ? "Создать обращение" : "Create ticket"}
            </button>
          )}
          {writable && !composing && <button type="button" className="r4-secondary s461-appeal" disabled={disabled} onClick={e => {
            origin.current = {y:window.scrollY,button:e.currentTarget};
            reset();
            setCategory("APPEAL");
            setRestriction("");
            setComposing(true);
          }}>{locale === "ru" ? "Обжаловать ограничение" : "Appeal a restriction"}</button>}
          {!(projectQueue || hours) && <h2>{text.mine} · {mine.length}</h2>}
          <div className="s461-listbar r71-history-tools">
            {!!mine.length && <select
              aria-label={ru ? "Статус обращения" : "Ticket status"}
              value={historyState}
              onChange={e => filterHistory(e.target.value)}>
              <option value="">{ru ? "Все статусы" : "All statuses"}</option>
              {Array.from(text.states, ([id,name]) =>
                <option value={id} key={id}>{name}</option>)}
            </select>}
            {refreshHistory}
          </div>
          {historyState && !!mine.length && <small role="status">
            {ru ? `Показано ${visible.length} из ${mine.length}`
              : `Showing ${visible.length} of ${mine.length}`}
          </small>}
          {!!mine.length && !visible.length && <button type="button"
            className="r4-secondary" onClick={() => filterHistory("")}>
            {ru ? "Нет совпадений · сбросить фильтр" : "No matches · clear filter"}
          </button>}
          {isOffline && (
            <p role="alert">
              {text.offline}
            </p>
          )}
          {!mine.length && <p>{text.empty}</p>}
          {!!visible.length && (
            <div className="s4r6-list r6-list">
              {visible.map((t) => (
                <button
                  key={t.ticket_id} className="s4r6-link"
                  data-testid={`ticket-row-${t.ticket_id}`}
                  disabled={busy}
                  aria-pressed={!composing && ticket === t}
                  style={{
                    textAlign: "left",
                    background:
                      !composing && ticket === t
                        ? "var(--accent-soft)"
                        : "var(--bg-subtle, var(--bg-canvas))",
                    color: "inherit",
                  }}
                  onClick={e => {
                    origin.current = {y:window.scrollY,button:e.currentTarget};
                    openConversation(t.ticket_id);
                  }}
                >
                  {t.kind === "COMPLAINT" && (locale === "ru" ? "Жалоба · " : "Complaint · ")}
                  {t.kind === "APPEAL" && (locale === "ru" ? "Апелляция · " : "Appeal · ")}
                  {t.subject_title}
                  {t.kind === "APPEAL" && appealDecision(t, locale === "ru") &&
                    <strong> · {locale === "ru" ? "Есть решение" : "Decision available"}</strong>}
                  <br />
                  <small>
                    <bdi>{destination}</bdi> · {text.states.get(t.state) ?? text.unknown}
                    <time dateTime={t.updated_at}>{formatTime(t.updated_at, locale, zone)}</time>
                  </small>
                </button>
              ))}
            </div>
          )}
          {!replyAllowed && <p>{text.readOnly}</p>}
        </section>
        </div>
        {composing && writable ? (
          <form ref={editorRef} data-r4-level="support-compose"
            className="at-box r7-compose"
            onSubmit={(e) => {
              e.preventDefault();
              if (!title.trim() || !body.trim() || disabled || (category === "APPEAL" && !appealId)) return;
              handleCreateTicket({
                communityId: projection.community_id,
                kind: category,
                restrictionId: appealId || null,
                subjectTitle: title.trim(),
                body: body.trim(),
              });
            }}
          >
            <h2>{text.create}</h2>
            <div className="r7-destination">
              <small>{ru ? "Куда" : "To"}</small>
              <strong><bdi>{destination}</bdi></strong>
            </div>
            <label>{ru ? "Тема" : "Topic"}
              <select style={field} value={category} disabled={disabled} onChange={e => {
                const choice = e.target.value;
                setCategory(choice === "COMPLAINT" || choice === "APPEAL" ? choice : "GENERAL");
                setRestriction("");
              }}>
                <option value="GENERAL">{text.question}</option>
                <option value="COMPLAINT">{locale === "ru" ? "Жалоба" : "Complaint"}</option>
                <option value="APPEAL">{locale === "ru" ? "Обжаловать ограничение" : "Appeal a restriction"}</option>
              </select>
            </label>
            {category === "APPEAL" && <>
              {mine.filter(t => t.kind === "APPEAL" && t.state !== "CLOSED").map(t =>
                <button key={t.ticket_id} type="button" disabled={disabled} onClick={() => openConversation(t.ticket_id)}>{locale === "ru" ? "Дополнить апелляцию" : "Add to appeal"} · {t.subject_title}</button>)}
              {restrictions.length ? <label>{locale === "ru" ? "Ваше ограничение" : "Your restriction"}
                <select style={field} required value={appealId} disabled={disabled}
                  onChange={e => setRestriction(e.target.value)}>
                  <option value="" disabled>{locale === "ru" ? "Выберите меру" : "Choose a restriction"}</option>
                  {restrictions.map(r => <option key={r.restriction_id} value={r.restriction_id}>
                    {text.appeal} {formatTime(r.created_at, locale, zone)} · {r.kind} · {r.resource_id}
                  </option>)}
                </select>
              </label> : <p role="status">{locale === "ru" ? "Нет доступных ограничений для обжалования. Здесь можно выбрать только своё действующее ограничение в этом сообществе, по которому ещё нет апелляции." :
                "No restrictions available to appeal. Only your active restrictions in this community without an existing appeal can be selected."}</p>}
            </>}
            <label>
              {ru ? "Заголовок обращения" : "Ticket title"}
              <input
                required
                maxLength={256}
                disabled={disabled}
                style={field}
                value={title}
                onChange={(e) => setTitle(e.target.value)}
              />
            </label>
            <label>
              {text.message}
              <textarea
                required
                rows={4}
                maxLength={2048}
                disabled={disabled}
                style={field}
                value={body}
                onChange={(e) => setBody(e.target.value)}
              />
            </label>
            <small>{text.safety}</small>
            <button type="submit" className="r6-primary"
              disabled={disabled || !title.trim() || !body.trim() || (category === "APPEAL" && !appealId)}>
              {ru ? "Отправить" : "Send"}
            </button>
            <button
              type="button" data-r4-back
              disabled={busy}
              style={{ background: "transparent", color: "inherit" }}
              onClick={() => {
                if (direct.current && props.composeFor) {
                  props.composeFor.onCancel();
                  return;
                }
                reset();
                setTitle("");
                setBody("");
                setRestriction("");
              }}
            >
              {text.cancel}
            </button>
          </form>
        ) : (
          ticket && (
            <section data-s4r6="" className="at-box" data-r4-level={tab === "mine" ? "personal-ticket" : undefined}
              style={{scrollMarginBlockStart: 76}}>
              {isOffline && <p role="alert">{text.offline}</p>}
              <h2 ref={conversation} tabIndex={-1} data-ticket-id={ticket.ticket_id}
                style={{ scrollMarginTop: 76 }}>{ticket.subject_title}</h2>
              <div style={{ display: "flex", flexWrap: "wrap", gap: 8 }}>
                <button type="button" className="r4-back" data-r4-back disabled={busy} onClick={() => {
                  reset();
                  handleSelectTicket("");
                }}>
                  {locale === "ru" ? "К списку обращений" : "Back to requests"}
                </button>
                {refreshHistory}
              </div>
              {appealResult(ticket, locale === "ru")}
              <Message zone={zone} own body={ticket.body} time={ticket.created_at} />
              {ticket.messages
                .filter((m) => m.visibility === "PUBLIC")
                .map((m) => (
                  <Message
                    zone={zone}
                    key={m.message_id}
                    own={m.author_subject_id === props.subjectId}
                    body={m.body}
                    time={m.created_at}
                  />
                ))}
              {!replyAllowed && <p>{text.readOnly}</p>}
              {closed && <p data-message="event">{text.closed} {ticket.resolution_note}</p>}
              {closed && (ticket as QueueTicket).can_reopen === false &&
                <p>{locale === "ru" ? "Повторное открытие недоступно" : "Reopening unavailable"}</p>}
              {replyAllowed && (!closed || (ticket as QueueTicket).can_reopen !== false) && (
                <form
                  className="stack-sm"
                  onSubmit={(e) => {
                    e.preventDefault();
                    const replyBody = reply.trim();
                    if (!replyBody || disabled) return;
                    handleSelectTicket(ticket.ticket_id);
                    if (closed) handleReopenTicket(ticket.ticket_id, replyBody);
                    else handleReplyTicket(ticket.ticket_id, replyBody, "PUBLIC");
                  }}
                >
                  <ReplyField internal={false} recipient={props.projectName || (locale === "ru" ? "Поддержка" : "Support")}
                    label={closed ? text.whyReopen : text.reply} required maxLength={2048} disabled={disabled}
                    value={reply} onChange={value => setReplies({...replies,[ticket.ticket_id]:value})} />
                  <button disabled={disabled || !reply.trim()}>
                    {closed ? text.reopen : text.sendReply}
                  </button>
                </form>
              )}
            </section>
          )
        )}
        {busy ? (
          <p role="status">{refreshing ? text.checking : text.sending}</p>
        ) : error ? (
          <p role="alert">{error}</p>
        ) : (
          feedback && <p role="status">{feedback}</p>
        )}
        </div>
        <div hidden={tab !== "hours"}>
        {props.communityId && projection.permitted_actions.includes("portal.support.read") && (
          <SupportSchedule zone={zone} defaultTimezone={projection.support_default_timezone ?? props.defaultTimezone} editable={effectivePermitted.has("portal.support.schedule")} tenant={activeTenantId} community={props.communityId} disabled={disabled} />
        )}
        </div>
        {tab === "mine" && !ticket && !composing && hasFAQ && <ProjectFAQ zone={zone} contacts={isOffline ? undefined : projection.support_contacts} />}
        {staff && !(tab === "mine" && composing && writable) && (
          <div className="r71-support-nav">
            <button type="button" disabled={busy} onClick={() => {
              reset();
              setAdvanced(true);
            }}>{text.workspace}</button>
          </div>
        )}
      </section>
    );
  }
  return (
    <section data-s4r6=""
      className="portal-workspace stack-md"
      data-testid="support-view"
      aria-label={copy.support.title}
      style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
    >
      {props.openProjects && <div className="at-box"><button disabled={busy} onClick={() => setAdvanced(false)}>{text.mine}</button></div>}
      {/* Header */}
      <header
        className="card portal-card stack-sm"
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <div className="row-between row-wrap" style={{ gap: "10px", minWidth: 0 }}>
          <div className="stack-xs" style={{ minWidth: 0 }}>
            <h1 style={{ margin: 0, fontSize: "1.25rem", overflowWrap: "anywhere" }}>
              {copy.support.title}
            </h1>
            <p className="text-sm text-muted" style={{ margin: 0 }}>
              {copy.support.subtitle}
            </p>
          </div>

          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="support-refresh-btn"
            disabled={phase === "LOADING" || busy}
            onClick={() => {
              void loadWorkspace();
            }}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.common.refreshBtn}
          </button>
        </div>

        {/* Support hours banner */}
        {projection && (
          <div
            className="card card-subtle stack-xs"
            data-testid="support-hours-banner"
            style={{ minWidth: 0, boxSizing: "border-box", padding: "12px" }}
          >
            <div className="row-between row-wrap" style={{ gap: "8px", minWidth: 0 }}>
              <strong className="text-sm">{copy.support.hoursHeading}</strong>
              <StatusBadge
                tone={projection.hours.available_now ? "ok" : "warn"}
                label={
                  projection.hours.available_now
                    ? copy.support.availableNow
                    : copy.support.offlineHours
                }
              />
            </div>
            <p className="text-sm text-muted" style={{ margin: 0, overflowWrap: "anywhere" }}>
              {scheduleLabel(projection.hours.schedule_label, locale === "ru")} ({projection.hours.timezone}) ·{" "}
              {copy.support.slaPrefix} {projection.hours.response_sla_minutes}{" "}
              {copy.support.slaMinutesSuffix}
            </p>
            {projection.hours.non_urgent_notice && (
              <p className="text-xs text-muted" style={{ margin: 0, overflowWrap: "anywhere" }}>
                {projection.hours.non_urgent_notice}
              </p>
            )}
          </div>
        )}

        {/* Non-claim OBSERVED_ONLY boundary banner */}
        <div
          className="card card-subtle stack-xs"
          data-testid="support-nonclaim-banner"
          role="note"
          style={{ minWidth: 0, boxSizing: "border-box", padding: "12px" }}
        >
          <strong className="text-sm">{copy.common.nonClaimHeading}</strong>
          <p className="text-xs text-muted" style={{ margin: 0, overflowWrap: "anywhere" }}>
            {copy.common.nonClaimNotice}
          </p>
        </div>
      </header>

      {/* Offline limited banner */}
      {isOffline && (
        <OfflineLimitedBanner
          scopeLabel={activeTenantId}
          onRetry={() => {
            void loadWorkspace();
          }}
          testId="support-offline-banner"
        />
      )}

      {/* Loading / Forbidden / Error states */}
      {phase === "LOADING" && (
        <LoadingState
          message={copy.common.loadingMessage}
          testId="support-loading-state"
        />
      )}

      {phase === "FORBIDDEN" && (
        <ErrorState
          code="FORBIDDEN"
          message={copy.common.forbiddenTitle}
          detail={copy.common.forbiddenBody}
          correlationId={loadError?.correlation_id ?? null}
          retryable={false}
          testId="support-forbidden-state"
        />
      )}

      {phase === "ERROR" && (
        <ErrorState
          code={loadError?.code ?? "INVALID_REQUEST"}
          correlationId={loadError?.correlation_id ?? null}
          retryable={loadError?.retryable ?? true}
          onRetry={() => {
            void loadWorkspace();
          }}
          testId="support-error-state"
        />
      )}

      {/* Feedback & error banners */}
      {feedback && (
        <div
          className="card state-panel state-panel--ok"
          data-testid="support-feedback"
          role="status"
          aria-live="polite"
          style={{
            minWidth: 0,
            boxSizing: "border-box",
            border: "1px solid var(--success, #15803D)",
          }}
        >
          <p className="text-sm" style={{ margin: 0, fontWeight: 600 }}>
            {feedback}
          </p>
        </div>
      )}

      {error && (
        <div
          className="card state-panel state-panel--danger"
          data-testid="support-error"
          role="alert"
          aria-live="assertive"
          style={{
            minWidth: 0,
            boxSizing: "border-box",
            border: "1px solid var(--danger, #B91C1C)",
          }}
        >
          <p className="text-sm" style={{ margin: 0, fontWeight: 600 }}>
            {error}
          </p>
        </div>
      )}

      {/* Main Support + OP Panels */}
      {(phase === "READY" || (phase === "OFFLINE_LIMITED" && projection !== null)) &&
        projection !== null && (
          <div className="portal-grid stack-md" style={{ minWidth: 0, maxWidth: "100%" }}>
            {projectQueue}
            <SupportTicketsPanel
              destinationId={projection.community_id}
              destinationName={props.projectName}
              locale={locale}
              busy={busy || isOffline}
              isTeam={isTeam}
              canAppeal={canAppeal}
              hours={projection.hours}
              tickets={projection.tickets.map(t => t.author_subject_id === props.subjectId || !isTeam
                ? {...t, messages: t.messages.filter(m => m.visibility === "PUBLIC")} : t)}
              restrictions={projection.appealable_restrictions}
              diagnostics={diagnosticsList}
              selectedTicketId={selectedTicketId}
              onSelectTicket={handleSelectTicket}
              onCreateTicket={handleCreateTicket}
              onReplyTicket={handleReplyTicket}
              onCloseTicket={handleCloseTicket}
              onReopenTicket={handleReopenTicket}
              onReviewAppeal={handleReviewAppeal}
              onLinkDiagnostic={handleLinkDiagnostic}
            />

            <SupportOpCasePanel
              locale={locale}
              busy={busy || isOffline}
              isOpEligible={isOpEligible}
              tickets={projection.tickets.map(t => t.author_subject_id === props.subjectId || !isTeam
                ? {...t, messages: t.messages.filter(m => m.visibility === "PUBLIC")} : t)}
              diagnostics={diagnosticsList}
              opCases={projection.op_cases}
              jitGrants={projection.jit_grants}
              lastDiagnostics={lastDiagnostics}
              onOpenOpCase={handleOpenOpCase}
              onRequestJit={handleRequestJit}
              onDecideJit={handleDecideJit}
              onReadDiagnostics={handleReadDiagnostics}
              onRevokeJit={handleRevokeJit}
            />
          </div>
        )}
    </section>
  );
}

export default SupportView;
