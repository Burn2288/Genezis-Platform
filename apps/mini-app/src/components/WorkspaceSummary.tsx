import "./ProjectDirections.css";
import {commands} from "../api/ftCommands";
import type { ReactNode } from "react";
import { useEffect, useState } from "react";
import { readResources, listBindings } from "../api/management";

type Props = { project: string; community: string; ru: boolean; setup: () => void; directions?: (summary?: Summary)=>ReactNode };
type Summary = { commands?: string; groups: number; verified: number; active: number; linked: number };

export function WorkspaceSummary({ project, community, ru, setup, directions }: Props) {
  const [state, set] = useState<Summary | "loading" | "failed">("loading");
  const [version, reload] = useState(0);
  useEffect(() => {
    let live = true;
    const controller = new AbortController();
    set("loading");
    Promise.all([readResources(project), listBindings(project)]).then(([resources, bindings]) => {
      if (!live) return;
      const groups = resources.result.items.filter(r => r.community_id === community && r.resource_type === "GROUP");
      const verified = groups.filter(r => ["ACTIVE", "VERIFIED"].includes(r.state) && r.is_administrator === true);
      const active = bindings.result.items.filter(b => b.project_id === project && b.binding_state === "ACTIVE" && b.bot_id);
      const linked = verified.filter(r => active.some(b => b.primary_resource_id === r.resource_id));
      set({ groups: groups.length, verified: verified.length, active: new Set(active.map(b => b.bot_id)).size,
        linked: linked.length });
      if (active.length===1 && linked.length===1 && active[0].binding_id) {
        void commands({project_id:project,resource_id:linked[0].resource_id,binding_id:active[0].binding_id},
          {op:"list"},undefined,controller.signal).then(view=>{
            if(!live || !view.catalog) return;
            const all=[...view.catalog.items.filter(x=>!x.custom),...view.commands];
            const label=all.filter(x=>x.enabled).length+" / "+all.length;
            set(prev=>typeof prev==="string"?prev:{...prev,commands:label});
          }).catch(()=>{ /* An unavailable command count does not invalidate connection data. */ });
      }
    }).catch(() => { if (live) set("failed"); });
    return () => { live = false; controller.abort(); };
  }, [project, community, version]);
  const t = (r: string, e: string) => ru ? r : e;
  if (state === "loading") return <>{directions?.()}<p role="status">{t("Проверяем подключения…", "Checking connections…")}</p></>;
  if (state === "failed") return <>{directions?.()}<div className="r4-card">
    <span role="status">{t("Статус подключений недоступен", "Connection status unavailable")}</span>
    <button className="r4-secondary" onClick={() => reload(n => n + 1)}>{t("Повторить", "Retry")}</button>
  </div></>;
  const next = !state.groups ? t("Добавить группу", "Add a group")
    : !state.active ? t("Подключить бота", "Connect a bot")
    : !state.linked || state.verified < state.groups ? t("Проверить привязку и права", "Review links and permissions") : null;
  if (directions) return <>{directions(state)}{next && <button className="r4-secondary" onClick={setup}>{next}</button>}</>;
  return <section className="r4-card" data-testid="workspace-summary">
    <div style={{display:"flex", gap:12, flexWrap:"wrap", justifyContent:"space-between"}}>
      <span>{t("Активные боты", "Active bots")} · <b>{state.active}</b></span>
      <span>{t("Группы с правами", "Groups with admin rights")} · <b>{state.verified}/{state.groups}</b></span>
    </div>
    {next ? <button type="button" className="r4-primary" onClick={setup}>{next}</button> :
      <small>{t("Подключение настроено. Выберите задачу ниже.", "Connection configured. Choose a task below.")}</small>}
  </section>;
}
