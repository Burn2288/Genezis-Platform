import { useState } from "react";
import { StatusBadge, type StatusTone } from "./StatusBadge";

export interface SupportHoursView {
  readonly community_id: string;
  readonly timezone: string;
  readonly schedule_label: string;
  readonly available_now: boolean;
  readonly response_sla_minutes: number;
  readonly non_urgent_notice: string;
}

export interface SupportTicketMessageView {
  readonly message_id: string;
  readonly author_subject_id: string;
  readonly visibility: string;
  readonly body: string;
  readonly created_at?: string;
}

export interface LinkedDiagnosticView {
  readonly diagnostic_ref_id: string;
  readonly operation_id: string;
  readonly visibility?: string;
}

export interface SupportTicketView {
  readonly ticket_id: string;
  readonly tenant_id?: string;
  readonly community_id: string;
  readonly author_subject_id: string;
  readonly kind: string;
  readonly state: string;
  readonly subject_title: string;
  readonly body: string;
  readonly restriction_id?: string | null;
  readonly topic_resource_id?: string | null;
  readonly assignee_id?: string | null;
  readonly escalated_queue_id?: string | null;
  readonly resolution_note?: string | null;
  readonly appeal_decision?: string | null;
  readonly appeal_reason_code?: string | null;
  readonly messages?: readonly SupportTicketMessageView[];
  readonly linked_diagnostics?: readonly LinkedDiagnosticView[];
  readonly version: number;
  readonly created_at?: string;
  readonly updated_at?: string;
}

export interface AppealRestrictionView {
  readonly restriction_id: string;
  readonly tenant_id?: string;
  readonly community_id?: string;
  readonly resource_id?: string;
  readonly subject_id: string;
  readonly kind: string;
  readonly status: string;
  readonly reason_code: string;
  readonly appeal_ticket_id?: string | null;
  readonly version?: number;
  readonly created_at?: string;
  readonly updated_at?: string;
}

export interface RedactedDiagnosticRefView {
  readonly diagnostic_ref_id: string;
  readonly operation_id: string;
  readonly resource_id?: string;
  readonly visibility?: string;
}

export interface SupportTicketsPanelProps {
  readonly locale: "ru" | "en";
  readonly busy: boolean;
  readonly isTeam: boolean;
  readonly canAppeal: boolean;
  readonly hours: SupportHoursView | null;
  readonly tickets: readonly SupportTicketView[];
  readonly restrictions: readonly AppealRestrictionView[];
  readonly diagnostics: readonly RedactedDiagnosticRefView[];
  readonly selectedTicketId: string;
  readonly onSelectTicket: (ticketId: string) => void;
  readonly onCreateTicket: (p: {
    communityId: string;
    kind: "GENERAL" | "APPEAL";
    subjectTitle: string;
    body: string;
    restrictionId?: string | null;
  }) => void;
  readonly onAssignTicket: (
    ticketId: string,
    assigneeId: string,
    reasonCode: string,
  ) => void;
  readonly onReplyTicket: (
    ticketId: string,
    body: string,
    visibility: "PUBLIC" | "INTERNAL",
  ) => void;
  readonly onEscalateTicket: (
    ticketId: string,
    targetQueueId: string,
    reasonCode: string,
  ) => void;
  readonly onCloseTicket: (ticketId: string, resolutionNote: string) => void;
  readonly onReopenTicket: (ticketId: string, body: string) => void;
  readonly onReviewAppeal: (
    ticketId: string,
    decision: "UPHOLD" | "OVERTURN" | "REDUCE",
    reasonCode: string,
  ) => void;
  readonly onLinkDiagnostic: (ticketId: string, operationId: string) => void;
}

interface SupportTicketsCopy {
  readonly heading: string;
  readonly subtitle: string;
  readonly hoursAvailable: string;
  readonly hoursOffline: string;
  readonly slaLabel: string;
  readonly createHeading: string;
  readonly kindLabel: string;
  readonly kindGeneral: string;
  readonly kindAppeal: string;
  readonly titleLabel: string;
  readonly bodyLabel: string;
  readonly restrictionLabel: string;
  readonly createBtn: string;
  readonly creatingBtn: string;
  readonly ticketsHeading: string;
  readonly ticketsEmpty: string;
  readonly restrictionsHeading: string;
  readonly restrictionsEmpty: string;
  readonly selectedHeading: string;
  readonly noneSelected: string;
  readonly versionPrefix: string;
  readonly assigneeLabel: string;
  readonly assignBtn: string;
  readonly replyLabel: string;
  readonly replyVisLabel: string;
  readonly visPublic: string;
  readonly visInternal: string;
  readonly replyBtn: string;
  readonly escalateQueueLabel: string;
  readonly escalateBtn: string;
  readonly resolutionLabel: string;
  readonly closeBtn: string;
  readonly reopenBtn: string;
  readonly appealHeading: string;
  readonly appealDecisionLabel: string;
  readonly decisionUphold: string;
  readonly decisionOverturn: string;
  readonly decisionReduce: string;
  readonly appealReasonLabel: string;
  readonly appealReviewBtn: string;
  readonly diagOperationLabel: string;
  readonly linkDiagBtn: string;
  readonly messagesHeading: string;
  readonly messagesEmpty: string;
  readonly linkedDiagHeading: string;
  readonly linkedDiagEmpty: string;
  readonly teamOnlyHint: string;
  readonly stateOpen: string;
  readonly stateAssigned: string;
  readonly stateEscalated: string;
  readonly stateClosed: string;
  readonly stateReopened: string;
}

const COPY: Record<"ru" | "en", SupportTicketsCopy> = {
  ru: {
    heading: "Обращения и апелляции",
    subtitle:
      "Создание обращений, изоляция внутренних заметок команды, CAS-переоткрытие и прицельный пересмотр ограничений.",
    hoursAvailable: "Поддержка доступна",
    hoursOffline: "Вне часов работы",
    slaLabel: "Ориентир SLA (мин)",
    createHeading: "Новое обращение",
    kindLabel: "Тип обращения",
    kindGeneral: "Общее обращение (GENERAL)",
    kindAppeal: "Апелляция по ограничению (APPEAL)",
    titleLabel: "Тема обращения",
    bodyLabel: "Описание",
    restrictionLabel: "ID ограничения (для апелляции)",
    createBtn: "Создать обращение",
    creatingBtn: "Создание...",
    ticketsHeading: "Список обращений",
    ticketsEmpty: "Обращений пока нет.",
    restrictionsHeading: "Ограничения для апелляции",
    restrictionsEmpty: "Ограничений не найдено.",
    selectedHeading: "Управление выбранным обращением",
    noneSelected: "Выберите обращение из списка выше.",
    versionPrefix: "версия",
    assigneeLabel: "Исполнитель (subject_id)",
    assignBtn: "Назначить",
    replyLabel: "Текст ответа / переоткрытия",
    replyVisLabel: "Видимость ответа",
    visPublic: "Публичный (PUBLIC)",
    visInternal: "Внутренний для команды (INTERNAL)",
    replyBtn: "Отправить ответ",
    escalateQueueLabel: "Очередь эскалации",
    escalateBtn: "Эскалировать",
    resolutionLabel: "Итог закрытия",
    closeBtn: "Закрыть обращение",
    reopenBtn: "Переоткрыть (CAS)",
    appealHeading: "Решение по апелляции и диагностическая ссылка",
    appealDecisionLabel: "Решение по ограничению",
    decisionUphold: "Оставить в силе (UPHOLD)",
    decisionOverturn: "Отменить (OVERTURN)",
    decisionReduce: "Смягчить (REDUCE)",
    appealReasonLabel: "Код причины",
    appealReviewBtn: "Применить решение",
    diagOperationLabel: "ID операции диагностики",
    linkDiagBtn: "Привязать диагностику",
    messagesHeading: "Сообщения обращения",
    messagesEmpty: "Сообщений пока нет.",
    linkedDiagHeading: "Привязанные ссылки OP-диагностики",
    linkedDiagEmpty: "Диагностические ссылки не привязаны.",
    teamOnlyHint: "Командные действия и апелляции доступны только участникам команды поддержки.",
    stateOpen: "ОТКРЫТО",
    stateAssigned: "НАЗНАЧЕНО",
    stateEscalated: "ЭСКАЛИРОВАНО",
    stateClosed: "ЗАКРЫТО",
    stateReopened: "ПЕРЕОТКРЫТО",
  },
  en: {
    heading: "Support Tickets & Appeals",
    subtitle:
      "Create tickets, enforce internal team note isolation, CAS reopen lifecycle, and measure-isolated restriction appeals.",
    hoursAvailable: "Support available",
    hoursOffline: "Outside support hours",
    slaLabel: "Target SLA (min)",
    createHeading: "New Ticket",
    kindLabel: "Ticket kind",
    kindGeneral: "General support (GENERAL)",
    kindAppeal: "Restriction appeal (APPEAL)",
    titleLabel: "Subject title",
    bodyLabel: "Description",
    restrictionLabel: "Restriction ID (for appeal)",
    createBtn: "Create ticket",
    creatingBtn: "Creating...",
    ticketsHeading: "Tickets",
    ticketsEmpty: "No tickets yet.",
    restrictionsHeading: "Appealable Restrictions",
    restrictionsEmpty: "No restrictions recorded.",
    selectedHeading: "Selected Ticket Actions",
    noneSelected: "Select a ticket from the list above.",
    versionPrefix: "v",
    assigneeLabel: "Assignee subject ID",
    assignBtn: "Assign ticket",
    replyLabel: "Reply / reopen message",
    replyVisLabel: "Reply visibility",
    visPublic: "Public (PUBLIC)",
    visInternal: "Internal team only (INTERNAL)",
    replyBtn: "Send reply",
    escalateQueueLabel: "Escalation queue",
    escalateBtn: "Escalate",
    resolutionLabel: "Resolution note",
    closeBtn: "Close ticket",
    reopenBtn: "Reopen (CAS)",
    appealHeading: "Appeal Review & Redacted Diagnostic Link",
    appealDecisionLabel: "Appeal decision",
    decisionUphold: "Uphold (UPHOLD)",
    decisionOverturn: "Overturn (OVERTURN)",
    decisionReduce: "Reduce (REDUCE)",
    appealReasonLabel: "Reason code",
    appealReviewBtn: "Submit appeal decision",
    diagOperationLabel: "Diagnostic operation ID",
    linkDiagBtn: "Link diagnostic ref",
    messagesHeading: "Ticket Messages",
    messagesEmpty: "No replies yet.",
    linkedDiagHeading: "Linked Redacted Diagnostics",
    linkedDiagEmpty: "No redacted diagnostics linked.",
    teamOnlyHint: "Team triage, escalation, closing, and appeal review require support team capability.",
    stateOpen: "OPEN",
    stateAssigned: "ASSIGNED",
    stateEscalated: "ESCALATED",
    stateClosed: "CLOSED",
    stateReopened: "REOPENED",
  },
};

function ticketStateMeta(
  state: string,
  copy: SupportTicketsCopy,
): { tone: StatusTone; label: string; icon: string } {
  const upper = state.toUpperCase();
  if (upper === "CLOSED") {
    return { tone: "ok", label: copy.stateClosed, icon: "✓" };
  }
  if (upper === "ESCALATED") {
    return { tone: "warn", label: copy.stateEscalated, icon: "!" };
  }
  if (upper === "REOPENED") {
    return { tone: "danger", label: copy.stateReopened, icon: "!" };
  }
  if (upper === "ASSIGNED") {
    return { tone: "info", label: copy.stateAssigned, icon: "i" };
  }
  return { tone: "neutral", label: copy.stateOpen, icon: "•" };
}

function restrictionTone(status: string): StatusTone {
  const upper = status.toUpperCase();
  if (upper === "OVERTURNED" || upper === "REDUCED") {
    return "ok";
  }
  if (upper === "UPHELD") {
    return "info";
  }
  return "warn";
}

export function SupportTicketsPanel({
  locale,
  busy,
  isTeam,
  canAppeal,
  hours,
  tickets,
  restrictions,
  diagnostics,
  selectedTicketId,
  onSelectTicket,
  onCreateTicket,
  onAssignTicket,
  onReplyTicket,
  onEscalateTicket,
  onCloseTicket,
  onReopenTicket,
  onReviewAppeal,
  onLinkDiagnostic,
}: SupportTicketsPanelProps) {
  const copy = COPY[locale];

  const [kind, setKind] = useState<"GENERAL" | "APPEAL">("GENERAL");
  const [subjectTitle, setSubjectTitle] = useState<string>("");
  const [body, setBody] = useState<string>("");
  const [restrictionId, setRestrictionId] = useState<string>(
    restrictions[0]?.restriction_id ?? "",
  );

  const [assigneeId, setAssigneeId] = useState<string>("subj-dev25-mod");
  const [replyBody, setReplyBody] = useState<string>("");
  const [replyVisibility, setReplyVisibility] = useState<"PUBLIC" | "INTERNAL">("PUBLIC");
  const [escalateQueueId, setEscalateQueueId] = useState<string>("L2_REVIEW");
  const [resolutionNote, setResolutionNote] = useState<string>("Resolved in support workspace");
  const [appealDecision, setAppealDecision] = useState<"UPHOLD" | "OVERTURN" | "REDUCE">(
    "OVERTURN",
  );
  const [appealReason, setAppealReason] = useState<string>("APPEAL_REVIEWED");
  const [diagOperationId, setDiagOperationId] = useState<string>(
    diagnostics[0]?.operation_id ?? "op-diag-alpha-1",
  );

  const activeTicket =
    tickets.find((t) => t.ticket_id === selectedTicketId) ?? tickets[0] ?? null;
  const activeTicketId = activeTicket?.ticket_id ?? "";
  const communityId = hours?.community_id ?? activeTicket?.community_id ?? "comm-alpha";
  const effectiveDiagOpId =
    diagOperationId.trim() || diagnostics[0]?.operation_id || "op-diag-alpha-1";

  const handleCreate = () => {
    const cleanTitle = subjectTitle.trim() || "Support request";
    const cleanBody = body.trim() || "Support ticket details";
    const cleanRestr = restrictionId.trim();
    onCreateTicket({
      communityId,
      kind,
      subjectTitle: cleanTitle,
      body: cleanBody,
      restrictionId: kind === "APPEAL" ? cleanRestr || null : null,
    });
  };

  return (
    <section
      className="card portal-card stack-md"
      data-testid="support-tickets-panel"
      style={{ minWidth: 0, maxWidth: "100%", overflowWrap: "anywhere" }}
    >
      <div className="stack-xs">
        <div
          style={{
            display: "flex",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: "8px",
          }}
        >
          <h2 style={{ margin: 0, fontSize: "1.05rem" }}>{copy.heading}</h2>
          {hours ? (
            <StatusBadge
              tone={hours.available_now ? "ok" : "warn"}
              icon={hours.available_now ? "✓" : "!"}
              label={hours.available_now ? copy.hoursAvailable : copy.hoursOffline}
              role="status"
            />
          ) : null}
        </div>
        <p className="muted" style={{ margin: 0, fontSize: "0.875rem" }}>
          {copy.subtitle}
        </p>
        {hours ? (
          <p className="muted" style={{ margin: 0, fontSize: "0.8125rem" }}>
            <code>{hours.schedule_label}</code> ({hours.timezone}) · {copy.slaLabel}:{" "}
            <strong>{hours.response_sla_minutes}</strong>
          </p>
        ) : null}
      </div>

      <div className="stack-sm" style={{ minWidth: 0, maxWidth: "100%" }}>
        <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.createHeading}</h3>

        <label className="stack-xs" style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
          <span className="field-label">{copy.kindLabel}</span>
          <select
            className="field-select"
            data-testid="ticket-kind-select"
            value={kind}
            disabled={busy}
            onChange={(e) => {
              const v = e.target.value;
              setKind(v === "APPEAL" ? "APPEAL" : "GENERAL");
            }}
            style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
          >
            <option value="GENERAL">{copy.kindGeneral}</option>
            <option value="APPEAL">{copy.kindAppeal}</option>
          </select>
        </label>

        <label className="stack-xs" style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
          <span className="field-label">{copy.titleLabel}</span>
          <input
            type="text"
            className="field-input"
            data-testid="ticket-title-input"
            value={subjectTitle}
            disabled={busy}
            onChange={(e) => setSubjectTitle(e.target.value)}
            style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
          />
        </label>

        <label className="stack-xs" style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
          <span className="field-label">{copy.bodyLabel}</span>
          <textarea
            className="field-textarea"
            data-testid="ticket-body-input"
            rows={2}
            value={body}
            disabled={busy}
            onChange={(e) => setBody(e.target.value)}
            style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
          />
        </label>

        <label className="stack-xs" style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
          <span className="field-label">{copy.restrictionLabel}</span>
          <input
            type="text"
            className="field-input"
            data-testid="ticket-restriction-input"
            value={restrictionId}
            disabled={busy}
            onChange={(e) => setRestrictionId(e.target.value)}
            style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
          />
        </label>

        <div style={{ display: "flex", flexWrap: "wrap", gap: "8px" }}>
          <button
            type="button"
            className="btn btn-primary touch-target"
            data-testid="ticket-create-btn"
            disabled={busy}
            onClick={handleCreate}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {busy ? copy.creatingBtn : copy.createBtn}
          </button>
        </div>
      </div>

      <div className="stack-xs" style={{ minWidth: 0, maxWidth: "100%" }}>
        <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.ticketsHeading}</h3>
        {tickets.length === 0 ? (
          <p className="muted" style={{ margin: 0, fontSize: "0.875rem" }}>
            {copy.ticketsEmpty}
          </p>
        ) : (
          <ul
            className="portal-list"
            style={{
              listStyle: "none",
              padding: 0,
              margin: 0,
              display: "flex",
              flexDirection: "column",
              gap: "8px",
            }}
          >
            {tickets.map((t) => {
              const meta = ticketStateMeta(t.state, copy);
              const isSelected = activeTicketId === t.ticket_id;
              return (
                <li
                  key={t.ticket_id}
                  data-testid={`ticket-row-${t.ticket_id}`}
                  onClick={() => onSelectTicket(t.ticket_id)}
                  style={{
                    border: isSelected
                      ? "2px solid var(--accent-primary, #0F766E)"
                      : "1px solid var(--border-hairline, #CBD5E1)",
                    borderRadius: "8px",
                    padding: "10px",
                    cursor: "pointer",
                    minWidth: 0,
                    maxWidth: "100%",
                    overflowWrap: "anywhere",
                  }}
                >
                  <div
                    style={{
                      display: "flex",
                      flexWrap: "wrap",
                      alignItems: "center",
                      justifyContent: "space-between",
                      gap: "6px",
                    }}
                  >
                    <strong>{t.subject_title}</strong>
                    <StatusBadge tone={meta.tone} icon={meta.icon} label={meta.label} />
                  </div>
                  <div className="muted" style={{ fontSize: "0.8rem", marginTop: "4px" }}>
                    <code>{t.ticket_id}</code> · {t.kind} · {copy.versionPrefix}
                    {t.version}
                    {t.assignee_id ? ` · ${t.assignee_id}` : ""}
                    {t.escalated_queue_id ? ` · ${t.escalated_queue_id}` : ""}
                    {t.restriction_id ? ` · ${t.restriction_id}` : ""}
                    {t.appeal_decision ? ` · ${t.appeal_decision}` : ""}
                  </div>
                </li>
              );
            })}
          </ul>
        )}
      </div>

      <div className="stack-xs" style={{ minWidth: 0, maxWidth: "100%" }}>
        <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.restrictionsHeading}</h3>
        {restrictions.length === 0 ? (
          <p className="muted" style={{ margin: 0, fontSize: "0.875rem" }}>
            {copy.restrictionsEmpty}
          </p>
        ) : (
          <ul
            className="portal-list"
            style={{
              listStyle: "none",
              padding: 0,
              margin: 0,
              display: "flex",
              flexDirection: "column",
              gap: "6px",
            }}
          >
            {restrictions.map((r) => (
              <li
                key={r.restriction_id}
                style={{
                  display: "flex",
                  flexWrap: "wrap",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: "6px",
                  padding: "8px 10px",
                  borderRadius: "6px",
                  border: "1px solid var(--border-hairline, #CBD5E1)",
                  minWidth: 0,
                }}
              >
                <span style={{ fontSize: "0.8125rem" }}>
                  <code>{r.restriction_id}</code> ({r.kind}) · {r.reason_code}
                </span>
                <StatusBadge tone={restrictionTone(r.status)} label={r.status} />
              </li>
            ))}
          </ul>
        )}
      </div>

      <div className="stack-sm" style={{ minWidth: 0, maxWidth: "100%" }}>
        <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.selectedHeading}</h3>
        {!activeTicket ? (
          <p className="muted" style={{ margin: 0, fontSize: "0.875rem" }}>
            {copy.noneSelected}
          </p>
        ) : (
          <p className="muted" style={{ margin: 0, fontSize: "0.8125rem" }}>
            <code>{activeTicket.ticket_id}</code> · {activeTicket.state} · {copy.versionPrefix}
            {activeTicket.version}
          </p>
        )}

        {!isTeam ? (
          <p className="muted" style={{ margin: 0, fontSize: "0.8125rem" }}>
            {copy.teamOnlyHint}
          </p>
        ) : null}

        <div className="stack-xs">
          <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
            <span className="field-label">{copy.assigneeLabel}</span>
            <input
              type="text"
              className="field-input"
              value={assigneeId}
              disabled={busy}
              onChange={(e) => setAssigneeId(e.target.value)}
              style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
            />
          </label>
          <button
            type="button"
            className="btn touch-target"
            data-testid="ticket-assign-btn"
            disabled={busy || !activeTicketId || !isTeam}
            onClick={() =>
              onAssignTicket(
                activeTicketId,
                assigneeId.trim() || "subj-dev25-mod",
                "TRIAGE_ASSIGNED",
              )
            }
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.assignBtn}
          </button>
        </div>

        <div className="stack-xs">
          <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
            <span className="field-label">{copy.replyLabel}</span>
            <textarea
              className="field-textarea"
              data-testid="ticket-reply-input"
              rows={2}
              value={replyBody}
              disabled={busy}
              onChange={(e) => setReplyBody(e.target.value)}
              style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
            />
          </label>
          <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
            <span className="field-label">{copy.replyVisLabel}</span>
            <select
              className="field-select"
              data-testid="ticket-reply-vis-select"
              value={replyVisibility}
              disabled={busy}
              onChange={(e) => {
                const v = e.target.value;
                setReplyVisibility(v === "INTERNAL" ? "INTERNAL" : "PUBLIC");
              }}
              style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
            >
              <option value="PUBLIC">{copy.visPublic}</option>
              <option value="INTERNAL">{copy.visInternal}</option>
            </select>
          </label>
          <div style={{ display: "flex", flexWrap: "wrap", gap: "8px" }}>
            <button
              type="button"
              className="btn btn-primary touch-target"
              data-testid="ticket-reply-btn"
              disabled={busy || !activeTicketId}
              onClick={() =>
                onReplyTicket(
                  activeTicketId,
                  replyBody.trim() || "Follow-up message",
                  replyVisibility,
                )
              }
              style={{ minHeight: "44px", minWidth: "44px" }}
            >
              {copy.replyBtn}
            </button>
            <button
              type="button"
              className="btn touch-target"
              data-testid="ticket-reopen-btn"
              disabled={busy || !activeTicketId}
              onClick={() =>
                onReopenTicket(activeTicketId, replyBody.trim() || "Reopen requested")
              }
              style={{ minHeight: "44px", minWidth: "44px" }}
            >
              {copy.reopenBtn}
            </button>
          </div>
        </div>

        <div className="stack-xs">
          <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
            <span className="field-label">{copy.escalateQueueLabel}</span>
            <input
              type="text"
              className="field-input"
              value={escalateQueueId}
              disabled={busy}
              onChange={(e) => setEscalateQueueId(e.target.value)}
              style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
            />
          </label>
          <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
            <span className="field-label">{copy.resolutionLabel}</span>
            <input
              type="text"
              className="field-input"
              value={resolutionNote}
              disabled={busy}
              onChange={(e) => setResolutionNote(e.target.value)}
              style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
            />
          </label>
          <div style={{ display: "flex", flexWrap: "wrap", gap: "8px" }}>
            <button
              type="button"
              className="btn touch-target"
              data-testid="ticket-escalate-btn"
              disabled={busy || !activeTicketId || !isTeam}
              onClick={() =>
                onEscalateTicket(
                  activeTicketId,
                  escalateQueueId.trim() || "L2_REVIEW",
                  "TIER2_ESCALATION",
                )
              }
              style={{ minHeight: "44px", minWidth: "44px" }}
            >
              {copy.escalateBtn}
            </button>
            <button
              type="button"
              className="btn touch-target"
              data-testid="ticket-close-btn"
              disabled={busy || !activeTicketId || !isTeam}
              onClick={() =>
                onCloseTicket(
                  activeTicketId,
                  resolutionNote.trim() || "Resolved in support workspace",
                )
              }
              style={{ minHeight: "44px", minWidth: "44px" }}
            >
              {copy.closeBtn}
            </button>
          </div>
        </div>

        <div className="stack-xs">
          <h4 style={{ margin: 0, fontSize: "0.9rem" }}>{copy.appealHeading}</h4>
          <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
            <span className="field-label">{copy.appealDecisionLabel}</span>
            <select
              className="field-select"
              data-testid="ticket-appeal-decision-select"
              value={appealDecision}
              disabled={busy}
              onChange={(e) => {
                const v = e.target.value;
                if (v === "UPHOLD" || v === "OVERTURN" || v === "REDUCE") {
                  setAppealDecision(v);
                }
              }}
              style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
            >
              <option value="UPHOLD">{copy.decisionUphold}</option>
              <option value="OVERTURN">{copy.decisionOverturn}</option>
              <option value="REDUCE">{copy.decisionReduce}</option>
            </select>
          </label>
          <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
            <span className="field-label">{copy.appealReasonLabel}</span>
            <input
              type="text"
              className="field-input"
              value={appealReason}
              disabled={busy}
              onChange={(e) => setAppealReason(e.target.value)}
              style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
            />
          </label>
          <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
            <span className="field-label">{copy.diagOperationLabel}</span>
            <input
              type="text"
              className="field-input"
              value={diagOperationId}
              disabled={busy}
              onChange={(e) => setDiagOperationId(e.target.value)}
              style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
            />
          </label>
          <div style={{ display: "flex", flexWrap: "wrap", gap: "8px" }}>
            <button
              type="button"
              className="btn touch-target"
              data-testid="ticket-appeal-review-btn"
              disabled={busy || !activeTicketId || !canAppeal}
              onClick={() =>
                onReviewAppeal(
                  activeTicketId,
                  appealDecision,
                  appealReason.trim() || "APPEAL_REVIEWED",
                )
              }
              style={{ minHeight: "44px", minWidth: "44px" }}
            >
              {copy.appealReviewBtn}
            </button>
            <button
              type="button"
              className="btn touch-target"
              data-testid="ticket-link-diag-btn"
              disabled={busy || !activeTicketId || !isTeam}
              onClick={() => onLinkDiagnostic(activeTicketId, effectiveDiagOpId)}
              style={{ minHeight: "44px", minWidth: "44px" }}
            >
              {copy.linkDiagBtn}
            </button>
          </div>
        </div>

        {activeTicket ? (
          <div className="stack-xs">
            <h4 style={{ margin: 0, fontSize: "0.9rem" }}>{copy.messagesHeading}</h4>
            {!activeTicket.messages || activeTicket.messages.length === 0 ? (
              <p className="muted" style={{ margin: 0, fontSize: "0.8125rem" }}>
                {copy.messagesEmpty}
              </p>
            ) : (
              <ul
                style={{
                  listStyle: "none",
                  padding: 0,
                  margin: 0,
                  display: "flex",
                  flexDirection: "column",
                  gap: "6px",
                }}
              >
                {activeTicket.messages.map((m) => (
                  <li
                    key={m.message_id}
                    style={{
                      padding: "8px 10px",
                      borderRadius: "6px",
                      border: "1px solid var(--border-hairline, #CBD5E1)",
                      fontSize: "0.8125rem",
                    }}
                  >
                    <div style={{ display: "flex", flexWrap: "wrap", gap: "6px", alignItems: "center" }}>
                      <strong>{m.author_subject_id}</strong>
                      <StatusBadge
                        tone={m.visibility === "INTERNAL" ? "warn" : "info"}
                        label={m.visibility}
                      />
                    </div>
                    <p style={{ margin: "4px 0 0" }}>{m.body}</p>
                  </li>
                ))}
              </ul>
            )}

            <h4 style={{ margin: "8px 0 0", fontSize: "0.9rem" }}>{copy.linkedDiagHeading}</h4>
            {!activeTicket.linked_diagnostics || activeTicket.linked_diagnostics.length === 0 ? (
              <p className="muted" style={{ margin: 0, fontSize: "0.8125rem" }}>
                {copy.linkedDiagEmpty}
              </p>
            ) : (
              <ul
                style={{
                  listStyle: "none",
                  padding: 0,
                  margin: 0,
                  display: "flex",
                  flexDirection: "column",
                  gap: "4px",
                  fontSize: "0.8125rem",
                }}
              >
                {activeTicket.linked_diagnostics.map((d) => (
                  <li key={d.diagnostic_ref_id}>
                    <code>{d.operation_id}</code> ({d.visibility ?? "OP_REDACTED"})
                  </li>
                ))}
              </ul>
            )}
          </div>
        ) : null}
      </div>
    </section>
  );
}

export default SupportTicketsPanel;
