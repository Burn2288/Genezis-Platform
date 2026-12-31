import { R7Filter } from "./R7Registry";
import { useHelpPosition } from "./useHelpPosition";
import "./PlatformHelp.css";
import { HelpImages, useHelpFiles, type HelpFile } from "./HelpFiles";
import { useEffect, useRef, useState } from "react";
import { callContract, newRequestId } from "../api/client";
import { R7Hint } from "./R7Support";

type State = "open" | "working" | "answered" | "closed";
type Filter = State | "waiting" | "all";
type Query = { state: Filter; q: string; offset: number };
type Item = {
  id: string;
  title: string;
  category: "account" | "project" | "technical" | "other";
  state: State;
  version: number;
  updated: string;
  author_name?: string | null;
  project_name?: string | null;
  project_id: string | null;
};
type Ticket = Item & {
  events: { files?: HelpFile[]; staff: boolean; body: string | null; state: State; sent: string }[];
};
type Page = { items: Item[]; more: boolean; can_staff: boolean };
type Command =
  | ({ action: "list" } & Query)
  | { action: "get"; id: string }
  | { action: "reply"; id: string; version: number; body: string }
  | { action: "status"; id: string; version: number; state: "working" | "closed" };

export function AdminHelp({ru, back, waiting}: {ru:boolean; back:()=>void; waiting:boolean}) {
  const tr = (a:string,b:string) => ru ? a : b;
  const states = {
    open: tr("Открыто","Open"),
    working: tr("В работе","In progress"),
    answered: tr("Отвечено","Answered"),
    closed: tr("Закрыто","Closed"),
  };
  const filters = {all:tr("Все статусы","All statuses"), waiting:tr("Ожидают ответа","Awaiting reply"), ...states};
  const categories = {
    account: tr("Аккаунт","Account"), project: tr("Проект","Project"),
    technical: tr("Техническая проблема","Technical issue"), other: tr("Другое","Other"),
  };
  const date = (value:string) => new Date(value).toLocaleString(ru?"ru-RU":"en-GB",
    {year:"numeric",month:"short",day:"numeric",hour:"2-digit",minute:"2-digit"});
  const [query, setQuery] = useState<Query>({state:waiting?"waiting":"all",q:"",offset:0});
  const [search, setSearch] = useState("");
  const [page, setPage] = useState<Page>();
  const [ticket, setTicket] = useState<Ticket>();
  const rememberPosition = useHelpPosition(ticket?.id, !!page);
  const attachments = useHelpFiles(ru, true, ticket?.id);
  const [drafts, setDrafts] = useState<Record<string,string>>({});
  const [busy, setBusy] = useState(false);
  const [error,setError] = useState("");
  const [conflict,setConflict] = useState(false);
  const pending = useRef(false);
  const retries = useRef(new Map<string,string>());
  const reply = ticket ? drafts[ticket.id] ?? "" : "";
  const title = ticket ? tr("Обращение","Ticket") : tr("Обращения пользователей","User tickets");
  const valid = (row:Item) => row && typeof row.id==="string" && !!row.id &&
    typeof row.title==="string" && !!row.title && Object.hasOwn(states,row.state) &&
    Object.hasOwn(categories,row.category) && Number.isSafeInteger(row.version) && row.version>0 &&
    Number.isFinite(Date.parse(row.updated)) &&
    (row.author_name==null || typeof row.author_name==="string") &&
    (row.project_name==null || typeof row.project_name==="string");

  async function run(command:Command) {
    if (pending.current) return;
    pending.current = true;
    setBusy(true);
    setError("");
    const write = command.action==="reply" || command.action==="status";
    if (command.action==="list") {
      setTicket(undefined);
      setPage(undefined);
      setQuery({state:command.state,offset:command.offset,q:command.q});
    }
    try {
      const sending = command.action === "reply" ? attachments : undefined;
      const input = {...command, staff:true, ...(sending ? {files:await sending.upload()} : {})};
      const key = JSON.stringify(input);
      const request_id = retries.current.get(key) ?? newRequestId("help");
      if (write) retries.current.set(key,request_id);
      const {result} = await callContract<Page | {ticket:Ticket}>(
        "FT.platform.admin.v1",{request_id,operation:"platform_help",input},{mutation:true});
      if (command.action==="list") {
        if (!("items" in result) || result.can_staff!==true || !Array.isArray(result.items) ||
          result.items.length>20 || typeof result.more!=="boolean" ||
          !result.items.every(row=>valid(row) && (command.state==="all" ||
            (command.state==="waiting" ? row.state==="open" || row.state==="working" :
              row.state===command.state)))) throw Error();
        setPage(result);
      } else {
        if (!("ticket" in result)) throw Error();
        const item = result.ticket;
        if (!valid(item) || item.id!==command.id || !Array.isArray(item.events) ||
            !item.events.every(e=>e && typeof e.staff==="boolean" && Object.hasOwn(states,e.state) &&
              (e.body===null || typeof e.body==="string") && Number.isFinite(Date.parse(e.sent))) ||
            (write && item.version<=command.version)) throw Error();
        setTicket(item);
        if (command.action==="reply") setDrafts(d=>({...d,[item.id]:""}));
      }
      setConflict(false);
      sending?.clear();
      retries.current.delete(key);
    } catch (e) {
      const status = (e as {httpStatus?:number})?.httpStatus;
      if (status===403 || status===401) {
        setTicket(undefined);
        setPage(undefined);
        setDrafts({});
        retries.current.clear();
        setError(tr("Нет доступа к очереди. Проверьте полномочия.","Queue access denied. Check permissions."));
      } else if (status===409) {
        setConflict(true);
        setError(tr("Обращение изменилось. Обновите карточку и проверьте ответ.",
          "Ticket changed. Refresh and review your reply."));
      } else {
        setError(write ? tr("Изменение не подтверждено. Повторите попытку.","Change unconfirmed. Retry.")
          : tr("Не удалось загрузить данные. Повторите попытку.","Could not load data. Retry."));
      }
    } finally {
      pending.current=false;
      setBusy(false);
    }
  }

  function list(next:Query) { void run({...next,action:"list"}); }
  useEffect(()=>{list({state:waiting?"waiting":"all",q:"",offset:0});},[waiting]);
  function change(state:"working"|"closed") {
    if (ticket && !conflict) void run({action:"status",state,id:ticket.id,version:ticket.version});
  }
  function author(row:Item) { return row.author_name?.trim() || tr("Пользователь","User"); }
  function project(row:Item) {
    return row.project_name?.trim() || (row.project_id ? tr("Проект недоступен","Project unavailable") : "");
  }
  return <section className="r4-section stack-sm" data-r7-help="" aria-busy={busy}>
    <div className="s2-head">
      <button type="button" className="r4-back r7-back" data-r4-back disabled={busy}
        aria-label={tr("Назад","Back")} onClick={()=>ticket ? list(query) : back()}>‹</button>
      <div className="r82-title">
        <h1>{title}</h1>
        <button type="button" className="r7-icon-action r82-refresh" disabled={busy}
          aria-label={tr("Обновить","Refresh")}
          onClick={()=>ticket ? void run({action:"get",id:ticket.id}) : list(query)}>↻</button>
        <R7Hint ru={ru} title={title} detail={tr(
          "Здесь обращения в GENEZIS. Ответа ожидают открытые обращения и обращения в работе. После ответа новое сообщение пользователя снова открывает обращение.",
          "These tickets go to GENEZIS. Open and in-progress tickets await a reply. A user message after an answer reopens the ticket.")}/>
      </div>
    </div>
    {busy && <small role="status">{tr("Выполняется…","Working…")}</small>}
    {error && <p role="alert">{error}</p>}
    {!ticket ? <>
      <form className="at-box stack-sm" onSubmit={e=>{
        e.preventDefault();
        list({...query,q:search.trim(),offset:0});
      }}>
        <div className="s2-line">
          <input type="search" value={search} maxLength={128} disabled={busy}
            aria-label={tr("Тема или ID обращения","Subject or ticket ID")}
            placeholder={tr("Тема или ID обращения","Subject or ticket ID")}
            onChange={e=>setSearch(e.target.value)}/>
          <button type="submit" className="r4-primary" disabled={busy}>{tr("Найти","Find")}</button>
        </div>
        <R7Filter disabled={busy} values={[query.state==="all"?"":query.state]}
          fields={[[tr("Статус","Status"),Object.entries(filters).filter(([id])=>id!=="all")]]}
          apply={([state])=>list({state:(state || "all") as Filter,q:search.trim(),offset:0})}/>
        {(query.q || query.state!=="all") && <button type="button" className="r4-secondary"
          disabled={busy} onClick={()=>{setSearch("");list({state:"all",q:"",offset:0});}}>
          {tr("Сбросить фильтры","Clear filters")}</button>}
      </form>
      {page && <>
        {!page.items.length && <p role="status">{tr("Обращений нет.","No tickets.")}</p>}
        <div className="r51-list r6-list">{page.items.map(row=>
          <button type="button" className="r51-row r6-row" key={row.id} disabled={busy}
            onClick={()=>{rememberPosition(); void run({action:"get",id:row.id});}}>
            <span style={{minWidth:0,flex:1,textAlign:"start",display:"grid",gap:3,overflowWrap:"anywhere"}}>
              <strong><bdi>{row.title}</bdi></strong>
              <small><bdi>{author(row)}</bdi> · {categories[row.category]}</small>
              {project(row) && <small><bdi>{project(row)}</bdi></small>}
              <small>{row.version===1 && row.state==="open" ? tr("Новое","New") : states[row.state]}
                {" · "}{date(row.updated)}</small>
            </span>
            <span aria-hidden="true">›</span>
          </button>)}</div>
        <div className="r6-actions">
          {query.offset>0 && <button disabled={busy} onClick={()=>list({...query,offset:query.offset-20})}>
            {tr("Назад","Previous")}</button>}
          {page.more && <button disabled={busy} onClick={()=>list({...query,offset:query.offset+20})}>
            {tr("Далее","Next")}</button>}
        </div>
      </>}
    </> : <>
      <section className="at-box stack-xs" style={{overflowWrap:"anywhere"}}>
        <h2><bdi>{ticket.title}</bdi></h2>
        <bdi>{author(ticket)}</bdi>
        {project(ticket) && <small>{tr("Связанный проект","Related project")} · <bdi>{project(ticket)}</bdi></small>}
        <small>{categories[ticket.category]} · {states[ticket.state]} · {date(ticket.updated)}</small>
        <details><summary>{tr("ID обращения","Ticket ID")}</summary><bdi>{ticket.id}</bdi></details>
      </section>
      <div className="r6-list s6-list">{ticket.events.map((event,index)=>
        <article key={index} style={{overflowWrap:"anywhere"}}>
          <strong><bdi>{event.staff?"GENEZIS":author(ticket)}</bdi></strong>
          <small> · {date(event.sent)} · {states[event.state]}</small>
          <HelpImages files={event.files} ru={ru} staff={true}/>
          {event.body && <p style={{whiteSpace:"pre-wrap"}}>{event.body}</p>}
        </article>)}</div>
      {ticket.state!=="closed" ? <>
        <form className="r4-form r6-stack" onSubmit={e=>{
          e.preventDefault();
          if (!busy && !conflict && reply.trim()) void run({action:"reply",id:ticket.id,
            version:ticket.version,body:reply.trim()});
        }}>
          <label>{tr("Ответ","Reply")}
            <textarea required rows={3} maxLength={4000} disabled={busy} value={reply}
              onChange={e=>{const text=e.target.value;setDrafts(d=>({...d,[ticket.id]:text}));}}/>
          </label>
          <div className="r85-help-send">{attachments.picker(busy)}
          <button type="submit" className="r4-primary" disabled={attachments.busy || busy || conflict || !reply.trim()}>
            {tr("Отправить","Send")}</button></div>
        </form>
        <div className="r6-actions">
          {ticket.state==="open" && <button type="button" disabled={busy || conflict}
            onClick={()=>change("working")}>{tr("Взять в работу","Start work")}</button>}
          <button type="button" className="r4-secondary" disabled={busy || conflict || !!reply.trim()}
            onClick={()=>change("closed")}>{tr("Закрыть обращение","Close ticket")}</button>
        </div>
      </> : reply && <label>{tr("Неотправленный ответ","Unsent reply")}
        <textarea readOnly value={reply}/></label>}
    </>}
  </section>;
}
