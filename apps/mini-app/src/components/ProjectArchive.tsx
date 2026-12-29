import { useId, useRef } from "react";
import type { ArchivedProject } from "../api/ftProjects";
import { eventLabels } from "./PersonalProjectCard";

export function LifecycleAction({ru, name, restore=false, busy, commit}: {
  ru:boolean; name:string; restore?:boolean; busy:boolean; commit:()=>void;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const title = useId();
  const action = restore ? (ru ? "Восстановить" : "Restore") : (ru ? "Архивировать" : "Archive");
  return <>
    <button type="button" className="r4-secondary" disabled={busy} onClick={()=>ref.current?.showModal()}>
      {restore ? action : ru ? "Архивировать проект" : "Archive project"}
    </button>
    <dialog ref={ref} aria-labelledby={title} className="at-box"
      style={{width:"min(90vw, 24rem)",boxSizing:"border-box",margin:"auto",color:"inherit",overflowWrap:"anywhere"}}>
      <h2 id={title}>{action} {ru ? "проект «" : "project “"}<bdi>{name}</bdi>{ru ? "»?" : "”?"}</h2>
      <p>{restore ? (ru
        ? "Проект вернётся в основной список. Проверьте подключения перед запуском автоматизации. Пропущенные сообщения не будут отправлены."
        : "The project will return to the main list. Verify connections before restarting automation. Missed messages won’t be sent.")
        : (ru
        ? "Автоматические действия, новые заявки и приглашения будут приостановлены. Настройки, права команды, анкеты, ответы и история сохранятся. Боты и группы останутся подключёнными. Проект можно восстановить."
        : "Automation, new applications and invitations will pause. Settings, team permissions, forms, responses and history will be kept. Bots and groups stay linked. You can restore the project.")}</p>
      <div className="r6-stack">
        <button type="button" className="r4-secondary" onClick={()=>ref.current?.close()}>{ru?"Отмена":"Cancel"}</button>
        <button type="button" className="r4-primary" disabled={busy} onClick={()=>{ref.current?.close();commit()}}>{action}</button>
      </div>
    </dialog>
  </>;
}

export function ArchivedProjects({items, ru, busy, restore}:{
  items:ArchivedProject[]; ru:boolean; busy:boolean; restore:(id:string)=>void;
}) {
  const date=(at:number)=>new Date(at*1000).toLocaleString(ru?"ru":"en");
  return <section className="r6-stack" aria-busy={busy}>
    {!items.length && <p>{ru?"Архив пуст":"Archive is empty"}</p>}
    {items.map(p=><article key={p.project_id} className="at-box" style={{overflowWrap:"anywhere"}}>
      <div className="s3-heading"><strong><bdi>{p.name}</bdi></strong>
        <span className="s3-status">{ru?"В архиве":"Archived"}</span></div>
      <small>{date(p.archived_at)}</small>
      <details>
        <summary style={{paddingBlock:12}}>{ru?"Настройки и история":"Settings and history"}</summary>
        <p>{p.description || (ru?"Нет описания":"No description")}</p>
        <p>{ru?"Язык":"Language"} · {p.locale}</p>
        <small>{ru?"Код проекта":"Project ID"} · <bdi>{p.project_id}</bdi></small>
        <h3>{ru?"Последние события":"Recent events"}</h3>
        {p.recent_events.map((e,i)=><p key={i}>{eventLabels[e.kind][ru?0:1]} · {date(e.at)}</p>)}
      </details>
      <LifecycleAction ru={ru} name={p.name} restore busy={busy} commit={()=>restore(p.project_id)}/>
    </article>)}
  </section>;
}
