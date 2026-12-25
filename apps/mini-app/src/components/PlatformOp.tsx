import { useRef, useState } from "react";
import { callContract, newRequestId } from "../api/client";
import {
  decideOpJit, openOpCase, requestOpJit,
  type OpCaseWire, type OpJitDecision, type OpJitGrantWire,
} from "../api/portal";
import { useI18n } from "../i18n";
import { useSession } from "../state/sessionContext";

type Workspace = {
  subject: string; project: string; resource: string; version: number;
  can_request: boolean; can_review: boolean; tickets: string[];
  cases: OpCaseWire[]; grants: OpJitGrantWire[];
};
const action = "diagnostics.read";
const seconds = 300;
const positive = (n: number) => Number.isSafeInteger(n) && n > 0;
const text = (s: string) => typeof s === "string" && !!s.trim();
const diagnostic = (g: OpJitGrantWire) => g.actions.length === 1 && g.actions[0] === action;

function valid(w: Workspace, subject: string, project: string, resource: string) {
  return w.subject === subject && w.project === project && w.resource === resource &&
    positive(w.version) && typeof w.can_request === "boolean" && typeof w.can_review === "boolean" &&
    Array.isArray(w.tickets) && w.tickets.every(text) &&
    Array.isArray(w.cases) && new Set(w.cases.map(c => c.case_id)).size === w.cases.length &&
    w.cases.every(c => c.tenant_id === project && c.target_resource_id === resource &&
      c.state === "OPEN" && text(c.case_id) && text(c.requester_id) && text(c.ticket_id) &&
      text(c.reason) && positive(c.version) && positive(c.duration_seconds) && c.duration_seconds <= 3600) &&
    Array.isArray(w.grants) && new Set(w.grants.map(g => g.jit_id)).size === w.grants.length &&
    w.grants.every(g => g.tenant_id === project && w.cases.some(c => c.case_id === g.case_id) &&
      text(g.jit_id) && text(g.requester_id) && positive(g.version) && positive(g.duration_seconds) &&
      Array.isArray(g.actions) && g.actions.every(text) &&
      ["PENDING","ACTIVE","EXPIRED","REVOKED","DENIED"].includes(g.state));
}

export function PlatformOp({ project, resource }: { project: string; resource: string }) {
  const { subjectId } = useSession();
  return subjectId ? <Panel key={subjectId} subject={subjectId} project={project} resource={resource} /> : null;
}

function Panel({ subject, project, resource }: { subject: string; project: string; resource: string }) {
  const { locale } = useI18n();
  const ru = locale === "ru";
  const [data, set] = useState<Workspace>();
  const [busy, wait] = useState(false);
  const [error, fail] = useState(false);
  const [ticket, select] = useState("");
  const [reason, edit] = useState("");
  const [review, confirm] = useState<{ id: string; decision: OpJitDecision }>();
  const pending = useRef(false);
  async function run(write?: () => Promise<void>) {
    if (pending.current) return;
    pending.current = true;
    wait(true);
    set(undefined);
    fail(false);
    confirm(undefined);
    try {
      if (write) await write();
      const { result } = await callContract<Workspace>("FT.platform.admin.v1", {
        operation: "op_workspace", request_id: newRequestId("op-workspace"), resource_id: resource,
      }, { mutation: true });
      if (!valid(result, subject, project, resource)) throw Error();
      select("");
      edit("");
      set(result);
    } catch {
      fail(true);
    } finally {
      pending.current = false;
      wait(false);
    }
  }
  function open(w: Workspace) {
    if (!w.can_request || !w.tickets.includes(ticket) || !reason.trim() || /[<>]/.test(reason)) return;
    void run(async () => {
      const { result: { op_case: c } } = await openOpCase(project, {
        ticketId: ticket, targetResourceId: resource, reason: reason.trim(),
        durationSeconds: seconds, expectedVersion: w.version,
      });
      if (c.tenant_id !== project || c.target_resource_id !== resource || c.ticket_id !== ticket ||
          c.requester_id !== subject || c.state !== "OPEN" || c.duration_seconds !== seconds) throw Error();
    });
  }
  function request(c: OpCaseWire) {
    const duration = Math.min(seconds, c.duration_seconds);
    void run(async () => {
      const { result: { jit_grant: g } } = await requestOpJit(project, {
        caseId: c.case_id, expectedCaseVersion: c.version, actions: [action], durationSeconds: duration,
      });
      if (g.tenant_id !== project || g.case_id !== c.case_id || g.requester_id !== subject ||
          g.state !== "PENDING" || !diagnostic(g) || g.duration_seconds !== duration) throw Error();
    });
  }
  function decide(g: OpJitGrantWire, decision: OpJitDecision) {
    if (!data?.can_review || g.requester_id === subject || g.state !== "PENDING") return;
    void run(async () => {
      const { result: { jit_grant: saved } } = await decideOpJit(project, {
        jitId: g.jit_id, expectedVersion: g.version, decision,
      });
      if (saved.tenant_id !== project || saved.case_id !== g.case_id || saved.jit_id !== g.jit_id ||
          saved.approver_id !== subject || saved.version !== g.version + 1 ||
          saved.state !== (decision === "APPROVE" ? "ACTIVE" : "DENIED")) throw Error();
    });
  }
  return <section className="ft-command" style={{ overflowWrap: "anywhere" }}>
    <button type="button" disabled={busy} onClick={() => void run()}>
      {data ? (ru ? "Обновить случаи OP" : "Refresh OP cases") : (ru ? "Диагностические случаи OP" : "OP diagnostic cases")}
    </button>
    {busy && <p role="status">{ru ? "Проверяем доступ…" : "Checking access…"}</p>}
    {error && <p role="alert">{ru ? "Данные OP не подтверждены. Проверьте права и обновите список перед повторным действием." : "OP data unavailable. Check permissions and reload before retrying."}</p>}
    {data && <>
      <button type="button" onClick={() => { set(undefined); confirm(undefined); edit(""); }}>{ru ? "Скрыть случаи" : "Hide cases"}</button>
      {data.can_request && (data.tickets.length ? <form className="ft-command" onSubmit={e => { e.preventDefault(); open(data); }}>
        <label>{ru ? "Обращение проекта" : "Project ticket"}
          <select required value={ticket} onChange={e => select(e.target.value)}>
            <option value="">—</option>
            {data.tickets.map(id => <option key={id}>{id}</option>)}
          </select>
        </label>
        <label>{ru ? "Причина диагностики" : "Diagnostic reason"}
          <textarea maxLength={512} required rows={2} value={reason} onChange={e => edit(e.target.value)} />
        </label>
        <p>{project} / {resource} · 5 {ru ? "мин. Доступ запрашивается отдельно." : "min. Request access separately."}</p>
        <button disabled={!ticket || !reason.trim() || /[<>]/.test(reason)}>{ru ? "Открыть случай" : "Open case"}</button>
      </form> : <p>{ru ? "Нет открытых обращений" : "No open tickets"}</p>)}
      {!data.cases.length && <p>{ru ? "Нет открытых случаев" : "No open cases"}</p>}
      {data.cases.map(c => {
        const grants = data.grants.filter(g => g.case_id === c.case_id);
        return <section className="at-box" key={c.case_id}>
          <strong>{c.case_id} · {c.ticket_id}</strong>
          <p>{c.requester_id} · {c.reason}</p>
          {data.can_request && c.requester_id === subject && data.tickets.includes(c.ticket_id) &&
            c.duration_seconds >= 60 && !grants.some(g => ["PENDING","ACTIVE"].includes(g.state)) &&
            <button type="button" onClick={() => request(c)}>
              {ru ? "Запросить временный доступ" : "Request temporary access"} · {action} · {Math.min(seconds,c.duration_seconds)} s
            </button>}
          {grants.map(g => <div key={g.jit_id}>
            <p>{g.jit_id} · {g.requester_id} · {g.state}</p>
            <p>{g.actions.join(", ")} · {g.duration_seconds} s</p>
            {g.expires_at && <p>{ru ? "Истекает" : "Expires"} · {g.expires_at}</p>}
            {g.state === "PENDING" && g.requester_id === subject &&
              <p>{ru ? "Решение принимает другой сотрудник" : "Another operator must decide"}</p>}
            {data.can_review && g.state === "PENDING" && g.requester_id !== subject &&
              diagnostic(g) && g.duration_seconds >= 60 && g.duration_seconds <= Math.min(seconds,c.duration_seconds) &&
              (review?.id === g.jit_id ? <>
                <p>{project} / {resource} · {g.requester_id} · {action} · {g.duration_seconds} s</p>
                <button type="button" onClick={() => decide(g, review.decision)}>
                  {review.decision === "APPROVE" ? (ru ? "Подтвердить одобрение" : "Confirm approval") : (ru ? "Подтвердить отказ" : "Confirm denial")}
                </button>
                <button type="button" onClick={() => confirm(undefined)}>{ru ? "Отмена" : "Cancel"}</button>
              </> : <>
                <button type="button" onClick={() => confirm({ id:g.jit_id, decision:"APPROVE" })}>{ru ? "Одобрить" : "Approve"}</button>
                <button type="button" onClick={() => confirm({ id:g.jit_id, decision:"DENY" })}>{ru ? "Отклонить" : "Deny"}</button>
              </>)}
          </div>)}
        </section>;
      })}
    </>}
  </section>;
}
