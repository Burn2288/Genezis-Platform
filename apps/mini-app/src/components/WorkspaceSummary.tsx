import { useEffect, useState } from "react";
import { readResources, listBindings } from "../api/management";

type Props = { project: string; community: string; ru: boolean; setup: () => void };
type Summary = { groups: number; verified: number; active: number; linked: number };

export function WorkspaceSummary({ project, community, ru, setup }: Props) {
  const [state, set] = useState<Summary | "loading" | "failed">("loading");
  const [version, reload] = useState(0);
  useEffect(() => {
    let live = true;
    set("loading");
    Promise.all([readResources(project), listBindings(project)]).then(([resources, bindings]) => {
      if (!live) return;
      const groups = resources.result.items.filter(r => r.community_id === community && r.resource_type === "GROUP");
      const verified = groups.filter(r => ["ACTIVE", "VERIFIED"].includes(r.state) && r.is_administrator === true);
      const active = bindings.result.items.filter(b => b.project_id === project && b.binding_state === "ACTIVE" && b.bot_id);
      const linked = verified.filter(r => active.some(b => b.primary_resource_id === r.resource_id));
      set({ groups: groups.length, verified: verified.length, active: new Set(active.map(b => b.bot_id)).size,
        linked: linked.length });
    }).catch(() => { if (live) set("failed"); });
    return () => { live = false; };
  }, [project, community, version]);
  const t = (r: string, e: string) => ru ? r : e;
  if (state === "loading") return <p role="status">{t("Проверяем подключения…", "Checking connections…")}</p>;
  if (state === "failed") return <div className="r4-card">
    <span role="status">{t("Статус подключений недоступен", "Connection status unavailable")}</span>
    <button className="r4-secondary" onClick={() => reload(n => n + 1)}>{t("Повторить", "Retry")}</button>
  </div>;
  const next = !state.groups ? t("Добавить группу", "Add a group")
    : !state.active ? t("Подключить бота", "Connect a bot")
    : !state.linked || state.verified < state.groups ? t("Проверить привязку и права", "Review links and permissions") : null;
  return <section className="r4-card" data-testid="workspace-summary">
    <div style={{display:"flex", gap:12, flexWrap:"wrap", justifyContent:"space-between"}}>
      <span>{t("Активные боты", "Active bots")} · <b>{state.active}</b></span>
      <span>{t("Группы с правами", "Groups with admin rights")} · <b>{state.verified}/{state.groups}</b></span>
    </div>
    {next ? <button type="button" className="r4-primary" onClick={setup}>{next}</button> :
      <small>{t("Подключение настроено. Выберите задачу ниже.", "Connection configured. Choose a task below.")}</small>}
  </section>;
}
