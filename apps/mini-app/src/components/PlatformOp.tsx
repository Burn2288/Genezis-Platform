import { useEffect, useRef, useState } from "react";
import { callContract, isApiError, newRequestId } from "../api/client";
import {
  decideOpJit, openOpCase, requestOpJit, revokeOpJit,
  type OpCaseWire, type OpJitDecision, type OpJitGrantWire,
} from "../api/portal";
import { useI18n } from "../i18n";
import { useSession } from "../state/sessionContext";

type Grant = OpJitGrantWire & { can_revoke?: boolean };
type Termination = { grant: Grant; close: boolean };
type Workspace = {
  server_secs?: number;
  subject: string; project: string; resource: string; version: number;
  can_request: boolean; can_review: boolean; tickets: string[];
  cases: OpCaseWire[]; grants: Grant[];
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

function canEnd(w: Workspace, g: Grant, close: boolean) {
  if (g.can_revoke !== true || !(g.requester_id === w.subject ? w.can_request : w.can_review) ||
      !["ACTIVE", "PENDING", "EXPIRED"].includes(g.state)) return false;
  if (!close) return g.state !== "EXPIRED";
  return !w.grants.some(other => other.case_id === g.case_id && other.jit_id !== g.jit_id &&
    ["PENDING", "ACTIVE"].includes(other.state));
}

function Lifetime({ grant, server, received, ru }: {
  grant: Grant; server?: number; received: number; ru: boolean;
}) {
  const [elapsed, tick] = useState(0);
  const expiry = Date.parse(grant.expires_at ?? "");
  const remaining = server && positive(server) && Number.isFinite(expiry)
    ? Math.max(0, Math.ceil(expiry / 1000 - server - elapsed)) : undefined;
  const running = grant.state === "ACTIVE" && remaining !== undefined && remaining > 0;
  useEffect(() => {
    if (!running) return;
    const timer = window.setInterval(() => tick((performance.now() - received) / 1000), 1000);
    return () => window.clearInterval(timer);
  }, [running, received]);
  const ended = grant.state === "EXPIRED" || (grant.state === "ACTIVE" && remaining === 0);
  return <>
    <p>{grant.jit_id} · {grant.requester_id} · {ended ? (ru ? "Срок истёк" : "Expired") : grant.state}</p>
    {grant.approved_at && <p>{ru ? "Одобрено" : "Approved"} · {grant.approved_at}</p>}
    {Number.isFinite(expiry) && <p>{ru ? "Срок до" : "Valid until"} · <time dateTime={grant.expires_at!}>{new Date(expiry).toISOString()}</time></p>}
    {grant.state === "ACTIVE" && <p>{remaining === undefined || ended
      ? (ru ? "Обновите случаи для проверки статуса" : "Refresh cases to verify status")
      : (ru ? "Осталось около " : "Approx. remaining ") + Math.floor(remaining / 60) + ":" + String(remaining % 60).padStart(2, "0")}</p>}
    {grant.revoked_at && <p>{ru ? "Отозвано" : "Revoked"} · {grant.revoked_at}</p>}
  </>;
}

export function PlatformOp({ project, resource }: { project: string; resource: string }) {
  const { authenticated, sessionId, subjectId } = useSession();
  return authenticated && sessionId && subjectId ?
    <Panel key={JSON.stringify([sessionId, subjectId, project, resource])} subject={subjectId} project={project} resource={resource} /> : null;
}

function Panel({ subject, project, resource }: { subject: string; project: string; resource: string }) {
  const { locale } = useI18n();
  const ru = locale === "ru";
  const [data, set] = useState<Workspace>();
  const [busy, wait] = useState(false);
  const [error, fail] = useState<"denied" | "unknown">();
  const [ticket, select] = useState("");
  const [reason, edit] = useState("");
  const [review, confirm] = useState<{ id: string; decision: OpJitDecision }>();
  const [ending, choose] = useState<Termination>();
  const [received, mark] = useState(0);
  const [notice, notify] = useState("");
  const pending = useRef(false);
  async function run(write?: () => Promise<void>, check?: (fresh: Workspace) => string) {
    if (pending.current) return;
    pending.current = true;
    choose(undefined);
    notify("");
    wait(true);
    set(undefined);
    fail(undefined);
    confirm(undefined);
    try {
      if (write) await write();
      const { result } = await callContract<Workspace>("FT.platform.admin.v1", {
        operation: "op_workspace", request_id: newRequestId("op-workspace"), resource_id: resource,
      }, { mutation: true });
      if (!valid(result, subject, project, resource)) throw Error();
      select("");
      edit("");
      if (check) notify(check(result));
      mark(performance.now());
      set(result);
    } catch (err) {
      select("");
      edit("");
      fail(isApiError(err) && (err.httpStatus === 401 || err.httpStatus === 403) ? "denied" : "unknown");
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
  function end({ grant: g, close }: Termination, code: string) {
    if (!data || !canEnd(data, g, close) || !["USER_REQUEST","COMPROMISE","POLICY_CHANGED"].includes(code)) return;
    void run(async () => {
      const { result } = await revokeOpJit(project, {
        jitId: g.jit_id, expectedVersion: g.version, closeCase: close, reason: code,
      });
      // FT returns "case" and "case_closed" alongside the grant.
      const response = result as typeof result & { case?: OpCaseWire | null; case_closed: boolean };
      const saved = response.jit_grant;
      const closed = response.case;
      if (saved.jit_id !== g.jit_id || saved.case_id !== g.case_id || saved.tenant_id !== project ||
          saved.version !== g.version + 1 || saved.state !== "REVOKED" || saved.requester_id !== g.requester_id ||
          !saved.revoked_at || response.case_closed !== close ||
          (close && (!closed || closed.case_id !== g.case_id || closed.tenant_id !== project ||
            closed.target_resource_id !== resource || closed.state !== "CLOSED" || !closed.closed_at))) throw Error();
    }, fresh => {
      if (close) {
        if (fresh.cases.some(c => c.case_id === g.case_id)) throw Error();
        return (ru ? "Доступ отозван, случай закрыт · " : "Access revoked, case closed · ") + g.case_id;
      }
      if (!fresh.grants.some(row => row.jit_id === g.jit_id && row.state === "REVOKED" &&
          row.version === g.version + 1 && row.case_id === g.case_id)) throw Error();
      return (ru ? "Доступ отозван · " : "Access revoked · ") + g.jit_id;
    });
  }
  return <section className="ft-command s6-op" style={{ overflowWrap: "anywhere" }}>
    <button type="button" disabled={busy} onClick={() => void run()}>
      {data ? (ru ? "Обновить случаи OP" : "Refresh OP cases") : (ru ? "Диагностические случаи OP" : "OP diagnostic cases")}
    </button>
    {busy && <p role="status">{ru ? "Проверяем доступ…" : "Checking access…"}</p>}
    {error === "denied" && <p role="alert">{ru
      ? "Доступ OP не подтверждён. Требуются отдельная сессия OP с FIDO2 и полномочия для проекта. Перед повторным действием проверьте состояние случая."
      : "OP access could not be verified. A separate OP session with FIDO2 and project permissions are required. Check the case before retrying."}</p>}
    {error === "unknown" && <p role="alert">{ru ? "Данные OP не подтверждены. Проверьте права и обновите список перед повторным действием." : "OP data unavailable. Check permissions and reload before retrying."}</p>}
    {data && notice && <p role="status">{notice}</p>}
    {data && <>
      <button type="button" onClick={() => { set(undefined); confirm(undefined); edit(""); }}>{ru ? "Скрыть случаи" : "Hide cases"}</button>
      {data.can_request && (data.tickets.length ? <details>
        <summary>{ru ? "Новый диагностический случай" : "New diagnostic case"}</summary>
        <form className="ft-command" onSubmit={e => { e.preventDefault(); open(data); }}>
        <label>{ru ? "Обращение проекта" : "Project ticket"}
          <select required value={ticket} onChange={e => select(e.target.value)}>
            <option value="">—</option>
            {data.tickets.map(id => <option key={id}>{id}</option>)}
          </select>
        </label>
        <label>{ru ? "Причина диагностики" : "Diagnostic reason"}
          <textarea maxLength={512} required rows={2} aria-invalid={/[<>]/.test(reason)} value={reason} onChange={e => edit(e.target.value)} />
        </label>
        {/[<>]/.test(reason) && <small role="alert">{ru ? "Уберите угловые скобки из причины." : "Remove angle brackets from the reason."}</small>}
        <p>{project} / {resource} · 5 {ru ? "мин. Доступ запрашивается отдельно." : "min. Request access separately."}</p>
        <button disabled={!ticket || !reason.trim() || /[<>]/.test(reason)}>{ru ? "Открыть случай" : "Open case"}</button>
      </form></details> : <p>{ru ? "Нет открытых обращений" : "No open tickets"}</p>)}
      {!data.cases.length && <p>{ru ? "Нет открытых случаев" : "No open cases"}</p>}
      <div className="r6-list s6-list">{data.cases.map(c => {
        const grants = data.grants.filter(g => g.case_id === c.case_id);
        return <section className="at-box" key={c.case_id}>
          <strong>{ru ? "Обращение" : "Ticket"} · {c.ticket_id}</strong>
          <p>{c.reason}</p>
          <details><summary>{ru ? "Сведения о случае" : "Case details"}</summary>
            <p>{c.case_id} · {c.requester_id}</p>
          </details>
          {data.can_request && c.requester_id === subject && data.tickets.includes(c.ticket_id) &&
            c.duration_seconds >= 60 && !grants.some(g => ["PENDING","ACTIVE"].includes(g.state)) &&
            <button type="button" onClick={() => request(c)}>
              {ru ? "Запросить временный доступ" : "Request temporary access"} · {action} · {Math.min(seconds,c.duration_seconds)} s
            </button>}
          {grants.map(g => <div key={g.jit_id}>
            <Lifetime grant={g} server={data.server_secs} received={received} ru={ru} />
            <p>{g.actions.join(", ")} · {g.duration_seconds} s</p>
            {ending?.grant.jit_id === g.jit_id ? <form className="ft-command" onSubmit={e => {
              e.preventDefault();
              end(ending, String(new FormData(e.currentTarget).get("reason")));
            }}>
              <p>{project} / {resource} · {c.case_id} · {g.jit_id}</p>
              <p>{ending.close ? (ru ? "Случай закроется вместе с доступом." : "The case will also close.")
                : (ru ? "Случай останется открыт. Повторный отзыв этого запроса невозможен." : "The case stays open. This grant cannot be revoked twice.")}</p>
              <label>{ru ? "Причина отзыва" : "Revocation reason"}
                <select name="reason" required defaultValue="">
                  <option value="">—</option>
                  <option value="USER_REQUEST">{ru ? "По запросу пользователя" : "User request"}</option>
                  <option value="COMPROMISE">{ru ? "Компрометация" : "Compromise"}</option>
                  <option value="POLICY_CHANGED">{ru ? "Изменение политики" : "Policy change"}</option>
                </select>
              </label>
              <button>{ending.close ? (ru ? "Подтвердить закрытие" : "Confirm closure") : (ru ? "Подтвердить отзыв" : "Confirm revocation")}</button>
              <button type="button" onClick={() => choose(undefined)}>{ru ? "Отмена" : "Cancel"}</button>
            </form> : !review && !ending && <>
              {canEnd(data, g, false) && <button type="button" onClick={() => choose({ grant:g, close:false })}>
                {ru ? "Отозвать доступ" : "Revoke access"}
              </button>}
              {canEnd(data, g, true) && <button type="button" onClick={() => choose({ grant:g, close:true })}>
                {ru ? "Отозвать и закрыть случай" : "Revoke and close case"}
              </button>}
            </>}
            {g.state === "PENDING" && g.requester_id === subject &&
              <p>{ru ? "Решение принимает другой сотрудник" : "Another operator must decide"}</p>}
            {!ending && data.can_review && g.state === "PENDING" && g.requester_id !== subject &&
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
      })}</div>
    </>}
  </section>;
}
