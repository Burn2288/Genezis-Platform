import {useState} from "react";
import type {CatalogItem, CatalogChange} from "../api/ftCommands";
import "./CommandCatalog.css";

const categories = [
  ["Модерация", ["warn","unwarn","warns","del","report","pin","unpin","slowmode"]],
  ["Информационные", ["help","rules","info","stats","admins"]],
  ["Управление участниками", ["ban","unban","mute","unmute","kick"]],
] as const;
const titles: Record<string,string> = {
  warn:"Записать предупреждение", unwarn:"Снять одно предупреждение", warns:"Узнать число предупреждений",
  del:"Удалить сообщение", report:"Передать номер сообщения владельцу", pin:"Закрепить сообщение",
  unpin:"Открепить сообщение", help:"Вывести включённые встроенные команды", rules:"Показать правила группы",
  info:"Показать ID и статус участника", stats:"Узнать число участников", admins:"Опубликовать ID открытых администраторов",
  ban:"Временно запретить участие", unban:"Снять запрет на вступление", mute:"Запретить отправку сообщений",
  unmute:"Вернуть обычные разрешения группы", kick:"Удалить с возможностью вернуться",
};
const result = {PENDING:"Ожидается подтверждение", UNKNOWN:"Результат неизвестен", SUCCESS:"Выполнено"};
export type CommandRank = { name:string; commands:string[]; mute_seconds:number; ban_seconds:number };
function Item({item,group,locked,toggle,ranks}:{ranks?:CommandRank[];item:CatalogItem;group:string;locked:boolean;toggle:(q:CatalogChange)=>void}){
  const [rules,setRules] = useState(item.rules ?? "");
  const n = item.name;
  const editRules = n==="rules" && !item.enabled;
  const rank = ["warn","del","mute","unmute","kick","ban","unban"].includes(n);
  const reply = rank || ["unwarn","pin","unpin","report"].includes(n);
  const rights = ["mute","unmute","kick","ban","unban"].includes(n) ? "ограничение участников" :
    n==="del" ? "удаление сообщений" : ["pin","unpin"].includes(n) ? "закрепление сообщений" : "администратор";
  return <article className="r85-command">
    <div className="r85-switch-line">
      <div><strong>/{n}</strong><span>{titles[n]}</span></div>
      {item.custom ? <small>Имя занято пользовательской командой</small> :
      <button type="button" role="switch" aria-label={"/"+n} aria-checked={item.enabled}
        disabled={locked || (editRules && !rules.trim())} onClick={()=>toggle({op:"toggle",item,...(editRules?{text:rules}:{})})}>
        {item.enabled?"Вкл":"Выкл"}</button>}
    </div>
    {n==="admins" && <small>По умолчанию выключено. Ответ владельцу будет виден всей группе.</small>}
    {editRules && !item.custom && <label>Правила группы<textarea rows={3} maxLength={1024} disabled={locked}
      value={rules} onChange={e=>setRules(e.currentTarget.value)} /></label>}
    <details><summary>Как использовать</summary>
      <p>{group} · <code>/{n}{n==="mute"?" 10":n==="ban"?" 1440":""}</code>{reply ? " в ответ на сообщение" :
        n==="info"||n==="warns" ? " о себе или в ответ на сообщение" : ""}</p>
      <p>Доступ · {rank ? ranks ? ["Владелец","Администратор",...ranks.filter(r=>r.commands.includes(n)).map(r=>{
          const limit=n==="mute"?r.mute_seconds:n==="ban"?r.ban_seconds:undefined;
          return r.name+(limit?" (до "+Math.floor(limit/60)+" мин)":"");
        })].join(", ") : "Ранги недоступны. Проверьте раздел «Модерация»" :
        ["unwarn","admins","pin","unpin"].includes(n)?"Владелец":n==="warns"?"Участник о себе, владелец о других":"Все участники"}</p>
      {rank && <small>Нужны действующие полномочия группы и более высокий ранг.</small>}
      <p>Права бота · {rights}</p>
      {n==="ban" && <p>1–43200 минут, по умолчанию 1440. Время ограничено полномочиями ранга.</p>}
      {(n==="unmute"||n==="unban") && <p>Только для ограничения, ранее подтверждённого этой командной системой. Срок должен совпасть.</p>}
      {n==="mute" && <p>Супергруппа · 1–1440 минут, по умолчанию 10.</p>}
      {n==="rules" && item.enabled && <p>{item.rules}</p>}
      {n==="report" && <p>Последние 20 жалоб доступны владельцу под каталогом.</p>}
      <small>{item.last ? result[item.last.status]+" · "+new Date(item.last.at*1000).toLocaleString("ru-RU"):"Выполнений нет"}</small>
    </details>
  </article>;
}

export function CommandCatalog({items,reports,group,locked,toggle,ranks}:{
  ranks?:CommandRank[];
  items:CatalogItem[]; reports:[number,number][];group:string;locked:boolean;toggle:(q:CatalogChange)=>void;
}){
  return <section className="r85-catalog">
    <h2>Команды бота</h2>
    <small>{group} · включено {items.filter(x=>x.enabled).length} из {items.filter(x=>!x.custom).length}</small>
    <p>Команды обрабатываются при опросе группы. Управление полномочиями — в разделе «Модерация».</p>
    {categories.map(([title,names])=><section key={title}><h3>{title}</h3>
      {names.map(n=>{
        const item=items.find(x=>x.name===n);
        return item ? <Item key={n+item.version} {...{item,group,locked,toggle,ranks}}/> :
          <p key={n}>/{n} · {n==="slowmode"?"Bot API позволяет читать задержку, но не менять её. Используйте настройки группы в Telegram.":"Недоступно"}</p>;
      })}
    </section>)}
    {!!reports.length && <details><summary>Жалобы на сообщения · {reports.length}</summary>
      {reports.map(([at,id],i)=><p key={i}>Сообщение №{id} · {new Date(at*1000).toLocaleString("ru-RU")}</p>)}</details>}
  </section>;
}
