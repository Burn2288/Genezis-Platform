import "./S4R6.css";
import { useState } from "react";
import { StatusBadge, type StatusTone } from "./StatusBadge";

export interface OpTicketRefView {
  readonly ticket_id: string;
  readonly subject_title?: string;
  readonly state?: string;
}

export interface OpDiagnosticRefView {
  readonly diagnostic_ref_id: string;
  readonly operation_id: string;
  readonly resource_id?: string;
  readonly visibility?: string;
}

export interface OpCaseView {
  readonly case_id: string;
  readonly tenant_id?: string;
  readonly ticket_id: string;
  readonly target_resource_id: string;
  readonly requester_id: string;
  readonly reason: string;
  readonly duration_seconds: number;
  readonly state: string;
  readonly version: number;
  readonly created_at?: string;
  readonly updated_at?: string;
  readonly closed_at?: string | null;
}

export interface OpJitGrantView {
  readonly jit_id: string;
  readonly case_id: string;
  readonly tenant_id?: string;
  readonly requester_id: string;
  readonly approver_id?: string | null;
  readonly actions: readonly string[];
  readonly duration_seconds: number;
  readonly state: string;
  readonly reason?: string | null;
  readonly version: number;
  readonly created_at?: string;
  readonly approved_at?: string | null;
  readonly expires_at?: string | null;
  readonly revoked_at?: string | null;
}

export interface OpDiagnosticsReadView {
  readonly operator_case_id: string;
  readonly jit_grant_id: string;
  readonly diagnostic_ref_id: string;
  readonly operation_id: string;
  readonly resource_id?: string;
  readonly visibility?: string;
  readonly tenant_redacted: boolean;
  readonly secrets_stripped: boolean;
  readonly reason_codes: readonly string[];
  readonly summary: string;
  readonly created_at?: string;
  readonly evaluated_at?: string;
}

export interface SupportOpCasePanelProps {
  readonly locale: "ru" | "en";
  readonly busy: boolean;
  readonly isOpEligible: boolean;
  readonly tickets: readonly OpTicketRefView[];
  readonly diagnostics: readonly OpDiagnosticRefView[];
  readonly opCases: readonly OpCaseView[];
  readonly jitGrants: readonly OpJitGrantView[];
  readonly lastDiagnostics: OpDiagnosticsReadView | null;
  readonly onOpenOpCase: (
    ticketId: string,
    reason: string,
    targetResourceId: string,
    durationSeconds: number,
  ) => void;
  readonly onRequestJit: (
    caseId: string,
    expectedCaseVersion: number,
    actions: readonly string[],
    durationSeconds: number,
  ) => void;
  readonly onDecideJit: (
    jitId: string,
    expectedVersion: number,
    decision: "APPROVE" | "DENY",
  ) => void;
  readonly onReadDiagnostics: (
    caseId: string,
    jitGrantId: string,
    operationId: string,
  ) => void;
  readonly onRevokeJit: (
    jitId: string,
    expectedVersion: number,
    closeCase: boolean,
    reason: string,
  ) => void;
}

interface SupportOpCopy {
  readonly heading: string;
  readonly subtitle: string;
  readonly laneEligible: string;
  readonly laneRestricted: string;
  readonly laneNotice: string;
  readonly ticketIdLabel: string;
  readonly resourceLabel: string;
  readonly reasonLabel: string;
  readonly durationLabel: string;
  readonly openCaseBtn: string;
  readonly casesHeading: string;
  readonly casesEmpty: string;
  readonly jitHeading: string;
  readonly jitEmpty: string;
  readonly jitDecisionLabel: string;
  readonly decisionApprove: string;
  readonly decisionDeny: string;
  readonly requestJitBtn: string;
  readonly decideJitBtn: string;
  readonly operationIdLabel: string;
  readonly readDiagBtn: string;
  readonly closeCaseLabel: string;
  readonly revokeJitBtn: string;
  readonly diagOutputHeading: string;
  readonly diagEmpty: string;
  readonly redactedYes: string;
  readonly secretsStrippedYes: string;
  readonly reasonsPrefix: string;
}

const COPY: Record<"ru" | "en", SupportOpCopy> = {
  ru: {
    heading: "OP-кейсы, JIT-доступ и редактированная диагностика",
    subtitle:
      "Строго изолированный OP-контур: открытие кейса по обращению, независимое согласование JIT и чтение редактированной диагностики.",
    laneEligible: "OP-контур доступен",
    laneRestricted: "Только OP-контур (403 для арендатора)",
    laneNotice:
      "Самосогласование JIT запрещено (403 SELF_APPROVAL_FORBIDDEN). Чтение диагностики возможно только при активном неистёкшем JIT.",
    ticketIdLabel: "ID обращения",
    resourceLabel: "Целевой ресурс",
    reasonLabel: "Причина кейса / отзыва",
    durationLabel: "Длительность (сек)",
    openCaseBtn: "Открыть OP-кейс",
    casesHeading: "OP-кейсы",
    casesEmpty: "OP-кейсов нет.",
    jitHeading: "JIT-гранты",
    jitEmpty: "JIT-грантов нет.",
    jitDecisionLabel: "Решение по JIT",
    decisionApprove: "Одобрить (APPROVE)",
    decisionDeny: "Отклонить (DENY)",
    requestJitBtn: "Запросить JIT",
    decideJitBtn: "Принять решение по JIT",
    operationIdLabel: "ID диагностической операции",
    readDiagBtn: "Прочитать диагностику",
    closeCaseLabel: "Закрыть OP-кейс при отзыве JIT",
    revokeJitBtn: "Отозвать JIT",
    diagOutputHeading: "Редактированный вывод диагностики",
    diagEmpty: "Диагностика ещё не запрашивалась.",
    redactedYes: "Данные арендатора скрыты",
    secretsStrippedYes: "Секреты удалены",
    reasonsPrefix: "Коды причин",
  },
  en: {
    heading: "OP Cases, JIT Access & Redacted Diagnostics",
    subtitle:
      "Strictly separated OP lane: ticket-anchored OP case, independent JIT authorization, and redacted diagnostics read.",
    laneEligible: "OP lane eligible",
    laneRestricted: "OP lane required (403 for tenant-only)",
    laneNotice:
      "Self-approval is denied fail-closed (403 SELF_APPROVAL_FORBIDDEN). Diagnostics read requires an active, unexpired JIT grant.",
    ticketIdLabel: "Ticket ID",
    resourceLabel: "Target resource ID",
    reasonLabel: "Case / revoke reason",
    durationLabel: "Duration (seconds)",
    openCaseBtn: "Open OP case",
    casesHeading: "OP Cases",
    casesEmpty: "No OP cases visible.",
    jitHeading: "JIT Grants",
    jitEmpty: "No JIT grants visible.",
    jitDecisionLabel: "JIT decision",
    decisionApprove: "Approve (APPROVE)",
    decisionDeny: "Deny (DENY)",
    requestJitBtn: "Request JIT",
    decideJitBtn: "Decide JIT",
    operationIdLabel: "Diagnostic operation ID",
    readDiagBtn: "Read diagnostics",
    closeCaseLabel: "Close OP case on JIT revoke",
    revokeJitBtn: "Revoke JIT",
    diagOutputHeading: "Redacted Diagnostics Output",
    diagEmpty: "No diagnostics read yet.",
    redactedYes: "Tenant redacted",
    secretsStrippedYes: "Secrets stripped",
    reasonsPrefix: "Reason codes",
  },
};

function opStateTone(state: string): StatusTone {
  const upper = state.toUpperCase();
  if (upper === "ACTIVE" || upper === "OPEN") {
    return "ok";
  }
  if (upper === "PENDING") {
    return "info";
  }
  if (upper === "REVOKED" || upper === "DENIED" || upper === "EXPIRED") {
    return "danger";
  }
  return "neutral";
}

export function SupportOpCasePanel({
  locale,
  busy,
  isOpEligible,
  tickets,
  diagnostics,
  opCases,
  jitGrants,
  lastDiagnostics,
  onOpenOpCase,
  onRequestJit,
  onDecideJit,
  onReadDiagnostics,
  onRevokeJit,
}: SupportOpCasePanelProps) {
  const copy = COPY[locale];

  const [ticketIdInput, setTicketIdInput] = useState<string>(tickets[0]?.ticket_id ?? "");
  const [targetResourceId, setTargetResourceId] = useState<string>("res-alpha-primary");
  const [reason, setReason] = useState<string>("Bounded redacted diagnostics inspection");
  const [durationInput, setDurationInput] = useState<string>("600");
  const [selectedCaseId, setSelectedCaseId] = useState<string>("");
  const [selectedJitId, setSelectedJitId] = useState<string>("");
  const [jitDecision, setJitDecision] = useState<"APPROVE" | "DENY">("APPROVE");
  const [operationIdInput, setOperationIdInput] = useState<string>(
    diagnostics[0]?.operation_id ?? "op-diag-alpha-1",
  );
  const [closeCaseOnRevoke, setCloseCaseOnRevoke] = useState<boolean>(true);

  const effectiveTicketId = ticketIdInput.trim() || tickets[0]?.ticket_id || "";
  const activeCase =
    opCases.find((c) => c.case_id === selectedCaseId) ??
    opCases[opCases.length - 1] ??
    null;
  const activeJit =
    jitGrants.find((j) => j.jit_id === selectedJitId) ??
    jitGrants[jitGrants.length - 1] ??
    null;
  const effectiveOperationId =
    operationIdInput.trim() || diagnostics[0]?.operation_id || "op-diag-alpha-1";

  const parsedDuration = (() => {
    const n = Number.parseInt(durationInput, 10);
    return Number.isFinite(n) && n >= 60 ? n : 600;
  })();

  return (
    <section data-s4r6=""
      className="card portal-card stack-md"
      data-testid="support-op-panel"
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
          <StatusBadge
            tone={isOpEligible ? "ok" : "warn"}
            icon={isOpEligible ? "✓" : "!"}
            label={isOpEligible ? copy.laneEligible : copy.laneRestricted}
            role="status"
          />
        </div>
        <p className="muted" style={{ margin: 0, fontSize: "0.875rem" }}>
          {copy.subtitle}
        </p>
        <p className="muted" style={{ margin: 0, fontSize: "0.8125rem" }}>
          {copy.laneNotice}
        </p>
      </div>

      <div className="stack-sm">
        <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
          <span className="field-label">{copy.ticketIdLabel}</span>
          <input
            type="text"
            className="field-input"
            value={ticketIdInput}
            placeholder={tickets[0]?.ticket_id ?? "tkt-alpha-1"}
            disabled={busy}
            onChange={(e) => setTicketIdInput(e.target.value)}
            style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
          />
        </label>

        <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
          <span className="field-label">{copy.resourceLabel}</span>
          <input
            type="text"
            className="field-input"
            value={targetResourceId}
            disabled={busy}
            onChange={(e) => setTargetResourceId(e.target.value)}
            style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
          />
        </label>

        <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
          <span className="field-label">{copy.reasonLabel}</span>
          <input
            type="text"
            className="field-input"
            value={reason}
            disabled={busy}
            onChange={(e) => setReason(e.target.value)}
            style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
          />
        </label>

        <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
          <span className="field-label">{copy.durationLabel}</span>
          <input
            type="number"
            className="field-input"
            min={60}
            max={3600}
            value={durationInput}
            disabled={busy}
            onChange={(e) => setDurationInput(e.target.value)}
            style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
          />
        </label>

        <div style={{ display: "flex", flexWrap: "wrap", gap: "8px" }}>
          <button
            type="button"
            className="btn btn-primary touch-target"
            data-testid="op-case-open-btn"
            disabled={busy || !isOpEligible || !effectiveTicketId}
            onClick={() =>
              onOpenOpCase(
                effectiveTicketId,
                reason.trim() || "Bounded OP diagnostics",
                targetResourceId.trim() || "res-alpha-primary",
                parsedDuration,
              )
            }
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.openCaseBtn}
          </button>
          <button
            type="button"
            className="btn touch-target"
            data-testid="op-jit-request-btn"
            disabled={busy || !isOpEligible || !activeCase}
            onClick={() => {
              if (!activeCase) return;
              onRequestJit(
                activeCase.case_id,
                activeCase.version,
                ["diagnostics.read"],
                parsedDuration,
              );
            }}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.requestJitBtn}
          </button>
        </div>
      </div>

      <div className="stack-xs">
        <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.casesHeading}</h3>
        {opCases.length === 0 ? (
          <p className="muted" style={{ margin: 0, fontSize: "0.875rem" }}>
            {copy.casesEmpty}
          </p>
        ) : (
          <ul className="s4r6-list"
            style={{
              listStyle: "none",
              padding: 0,
              margin: 0,
              display: "flex",
              flexDirection: "column",
              gap: "6px",
            }}
          >
            {opCases.map((c) => {
              const selected = activeCase?.case_id === c.case_id;
              return (
                <li
                  key={c.case_id}
                  role="button" tabIndex={0} aria-pressed={selected}
                  onKeyDown={event => {
                    if (event.key === "Enter" || event.key === " ") {
                      event.preventDefault();
                      setSelectedCaseId(c.case_id);
                    }
                  }}
                  onClick={() => setSelectedCaseId(c.case_id)}
                  style={{
                    padding: "8px 10px",
                    borderRadius: "6px",
                    cursor: "pointer",
                    border: selected
                      ? "2px solid var(--accent-primary, #0F766E)"
                      : "1px solid var(--border-hairline, #CBD5E1)",
                    fontSize: "0.8125rem",
                  }}
                >
                  <div style={{ display: "flex", flexWrap: "wrap", justifyContent: "space-between", gap: "6px" }}>
                    <code>{c.case_id}</code>
                    <StatusBadge tone={opStateTone(c.state)} label={c.state} />
                  </div>
                  <div className="muted" style={{ marginTop: "4px" }}>
                    {c.ticket_id} · {c.requester_id} · v{c.version}
                  </div>
                </li>
              );
            })}
          </ul>
        )}
      </div>

      <div className="stack-xs">
        <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.jitHeading}</h3>
        {jitGrants.length === 0 ? (
          <p className="muted" style={{ margin: 0, fontSize: "0.875rem" }}>
            {copy.jitEmpty}
          </p>
        ) : (
          <ul className="s4r6-list"
            style={{
              listStyle: "none",
              padding: 0,
              margin: 0,
              display: "flex",
              flexDirection: "column",
              gap: "6px",
            }}
          >
            {jitGrants.map((j) => {
              const selected = activeJit?.jit_id === j.jit_id;
              return (
                <li
                  key={j.jit_id}
                  role="button" tabIndex={0} aria-pressed={selected}
                  onKeyDown={event => {
                    if (event.key === "Enter" || event.key === " ") {
                      event.preventDefault();
                      setSelectedJitId(j.jit_id);
                    }
                  }}
                  onClick={() => setSelectedJitId(j.jit_id)}
                  style={{
                    padding: "8px 10px",
                    borderRadius: "6px",
                    cursor: "pointer",
                    border: selected
                      ? "2px solid var(--accent-primary, #0F766E)"
                      : "1px solid var(--border-hairline, #CBD5E1)",
                    fontSize: "0.8125rem",
                  }}
                >
                  <div style={{ display: "flex", flexWrap: "wrap", justifyContent: "space-between", gap: "6px" }}>
                    <code>{j.jit_id}</code>
                    <StatusBadge tone={opStateTone(j.state)} label={j.state} />
                  </div>
                  <div className="muted" style={{ marginTop: "4px" }}>
                    {j.case_id} · {j.requester_id}
                    {j.approver_id ? ` -> ${j.approver_id}` : ""} · v{j.version}
                  </div>
                </li>
              );
            })}
          </ul>
        )}

        <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
          <span className="field-label">{copy.jitDecisionLabel}</span>
          <select
            className="field-select"
            value={jitDecision}
            disabled={busy}
            onChange={(e) =>
              setJitDecision(e.target.value === "DENY" ? "DENY" : "APPROVE")
            }
            style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
          >
            <option value="APPROVE">{copy.decisionApprove}</option>
            <option value="DENY">{copy.decisionDeny}</option>
          </select>
        </label>

        <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
          <span className="field-label">{copy.operationIdLabel}</span>
          <input
            type="text"
            className="field-input"
            value={operationIdInput}
            disabled={busy}
            onChange={(e) => setOperationIdInput(e.target.value)}
            style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
          />
        </label>

        <label
          style={{
            display: "flex",
            alignItems: "center",
            gap: "8px",
            minHeight: "44px",
            cursor: "pointer",
          }}
        >
          <input
            type="checkbox"
            checked={closeCaseOnRevoke}
            disabled={busy}
            onChange={(e) => setCloseCaseOnRevoke(e.target.checked)}
          />
          <span style={{ fontSize: "0.875rem" }}>{copy.closeCaseLabel}</span>
        </label>

        <div style={{ display: "flex", flexWrap: "wrap", gap: "8px" }}>
          <button
            type="button"
            className="btn touch-target"
            data-testid="op-jit-decide-btn"
            disabled={busy || !isOpEligible || !activeJit}
            onClick={() => {
              if (!activeJit) return;
              onDecideJit(activeJit.jit_id, activeJit.version, jitDecision);
            }}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.decideJitBtn}
          </button>
          <button
            type="button"
            className="btn btn-primary touch-target"
            data-testid="op-diag-read-btn"
            disabled={busy || !isOpEligible || !activeCase || !activeJit}
            onClick={() => {
              if (!activeCase || !activeJit) return;
              onReadDiagnostics(activeCase.case_id, activeJit.jit_id, effectiveOperationId);
            }}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.readDiagBtn}
          </button>
          <button
            type="button"
            className="btn touch-target"
            data-testid="op-jit-revoke-btn"
            disabled={busy || !isOpEligible || !activeJit}
            onClick={() => {
              if (!activeJit) return;
              onRevokeJit(
                activeJit.jit_id,
                activeJit.version,
                closeCaseOnRevoke,
                reason.trim() || "Diagnostics completed",
              );
            }}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.revokeJitBtn}
          </button>
        </div>
      </div>

      <div
        className="stack-xs"
        data-testid="op-diag-output"
        style={{
          padding: "10px",
          borderRadius: "8px",
          border: "1px solid var(--border-hairline, #CBD5E1)",
          backgroundColor: "var(--bg-subtle, #F8FAFC)",
          minWidth: 0,
          maxWidth: "100%",
          overflowWrap: "anywhere",
        }}
      >
        <h3 style={{ margin: 0, fontSize: "0.9rem" }}>{copy.diagOutputHeading}</h3>
        {!lastDiagnostics ? (
          <p className="muted" style={{ margin: 0, fontSize: "0.8125rem" }}>
            {copy.diagEmpty}
          </p>
        ) : (
          <div className="stack-xs" style={{ fontSize: "0.8125rem" }}>
            <div style={{ display: "flex", flexWrap: "wrap", gap: "6px" }}>
              <code>{lastDiagnostics.operation_id}</code>
              {lastDiagnostics.tenant_redacted ? (
                <StatusBadge tone="ok" icon="✓" label={copy.redactedYes} />
              ) : null}
              {lastDiagnostics.secrets_stripped ? (
                <StatusBadge tone="info" icon="i" label={copy.secretsStrippedYes} />
              ) : null}
            </div>
            <p style={{ margin: 0 }}>{lastDiagnostics.summary}</p>
            <p className="muted" style={{ margin: 0 }}>
              {copy.reasonsPrefix}: {lastDiagnostics.reason_codes.join(", ")}
            </p>
          </div>
        )}
      </div>
    </section>
  );
}

export default SupportOpCasePanel;
