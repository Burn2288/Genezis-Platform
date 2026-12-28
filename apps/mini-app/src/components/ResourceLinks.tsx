import { useState } from "react";
import { R3Icon } from "./R3";
import "./ResourceLinks.css";

export type LinkItem = {
  id: string; name: string; status: string; detail?: string; related?: readonly string[];
  action?: {label:string; run:()=>void};
};

type Props = {
  locale: "ru" | "en";
  query: string;
  search: (text: string) => void;
  bots: readonly LinkItem[] | null;
  groups: readonly LinkItem[] | null;
  onOpenBot?: (id: string) => void;
  onOpenGroup?: (id: string) => void;
  onAddBot?: () => void;
  onAddGroup?: () => void;
};

const key = "r3.resource-layout.v1";
export function ResourceLinks({locale, query, search, bots, groups, onOpenBot, onOpenGroup, onAddBot, onAddGroup}: Props) {
  const ru = locale === "ru";
  const term = query.trim().toLocaleLowerCase(locale);
  const searchable = (bots?.length ?? 0) + (groups?.length ?? 0) > 3;
  const [list, setList] = useState(() => {
    try { return localStorage.getItem(key) !== "tiles"; } catch { return true; }
  });
  function change(next: boolean) {
    setList(next);
    try { localStorage.setItem(key, next ? "list" : "tiles"); } catch { /* Keep the session view. */ }
  }
  function collection(bot: boolean, items: readonly LinkItem[] | null, open?: (id: string) => void, add?: () => void) {
    const visible = items?.filter(item => !searchable || !term ||
      [item.name, item.status, ...(item.related ?? [])].some(value => value.toLocaleLowerCase(locale).includes(term)));
    return <section>
      <h3>{bot ? (ru ? "Боты" : "Bots") : (ru ? "Группы и каналы" : "Groups and channels")}{items && <> · {visible?.length}{searchable && term && ` / ${items.length}`}</>}</h3>
      {items === null ? <p role="status">{ru ? "Сведения недоступны" : "Data unavailable"}</p>
        : !items.length ? <p>{ru ? "Подключений пока нет" : "No connections yet"}</p>
        : !visible?.length ? <p role="status">{ru ? "Совпадений нет" : "No matches"}</p>
        : <div className={list ? "rl-list" : "rl-tiles"}>
          {visible.map(item => <details key={item.id}>
            <summary>
              <R3Icon name={bot ? "bot" : "chat"} size={20}/>
              <span><strong><bdi>{item.name}</bdi></strong><small>{item.status}</small></span>
              <R3Icon name="go" size={16} />
            </summary>
            <div className="rl-info">
              {item.detail && <p>{item.detail}</p>}
              {!!item.related?.length && <ul>{item.related.map((name,i) => <li key={i}><bdi>{name}</bdi></li>)}</ul>}
              {item.action && <button type="button" onClick={item.action.run}>{item.action.label}</button>}
              {open && <button type="button" onClick={() => open(item.id)}>
                {bot ? (ru ? "Открыть бота" : "Open bot") : (ru ? "Открыть ресурс" : "Open resource")}
              </button>}
            </div>
          </details>)}
        </div>}
      {add && <button type="button" onClick={add}><R3Icon name="plus" size={16} /> {bot ? (ru ? "Добавить бота" : "Add bot")
        : (ru ? "Добавить группу или канал" : "Add group or channel")}</button>}
    </section>;
  }
  return <div className="r3-links s3-scope">
    {searchable && <input type="search" value={query} onChange={e => search(e.target.value)}
      aria-label={ru ? "Поиск по подключениям" : "Search connections"}
      placeholder={ru ? "Бот, группа или канал" : "Bot, group or channel"} />}
    <div role="group" aria-label={ru ? "Вид подключений" : "Connection layout"}>
      <button type="button" aria-pressed={!list} onClick={() => change(false)}><svg viewBox="0 0 20 20" width="16" height="16" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.5">
        <path d="M2 2h6v6H2zM12 2h6v6h-6zM2 12h6v6H2zM12 12h6v6h-6z" />
      </svg> {ru ? "Плитки" : "Tiles"}</button>
      <button type="button" aria-pressed={list} onClick={() => change(true)}><R3Icon name="log" size={16}/>{ru ? "Список" : "List"}</button>
    </div>
    {!!bots?.length && <p className="rl-binding-note">{ru
      ? "Статус привязки не подтверждает, что бот сейчас отвечает."
      : "Binding status does not indicate whether the bot is responding now."}</p>}
    {collection(true, bots, onOpenBot, onAddBot)}
    {collection(false, groups, onOpenGroup, onAddGroup)}
  </div>;
}
