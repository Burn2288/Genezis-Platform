type Item = {
  resource: string;
  until: number | null;
  join_blocked: boolean;
  messages_blocked: boolean;
  media_blocked: boolean;
};

type Snapshot = {
  subject_id: string;
  tenant_id: string;
  community_id: string;
  checked_at: number;
  items: Item[];
};

type Props = {
  subject: string;
  tenant: string;
  community: string;
  locale: "ru" | "en";
  snapshot: unknown;
};

function validTime(n: unknown): n is number {
  return typeof n === "number" && Number.isSafeInteger(n) && n > 0 && n < 253402300800;
}

function matches(value: unknown, p: Props): value is Snapshot {
  if (!value || typeof value !== "object") return false;
  const s = value as Partial<Snapshot>;
  const at = s.checked_at;
  return s.subject_id === p.subject && s.tenant_id === p.tenant && s.community_id === p.community &&
    validTime(at) && Array.isArray(s.items) && s.items.every((r: Item) =>
      r && typeof r.resource === "string" && r.resource.trim() &&
      (r.until === null || (validTime(r.until) && r.until > at)) &&
      [r.join_blocked, r.messages_blocked, r.media_blocked].every(v => typeof v === "boolean") &&
      (r.join_blocked || r.messages_blocked || r.media_blocked));
}

export function OwnRestrictions(props: Props) {
  const { snapshot, locale } = props;
  const ru = locale === "ru";
  const date = (n: number) => new Date(n * 1000).toLocaleString(locale, {
    dateStyle: "medium", timeStyle: "short",
  });
  return <details className="card s5-own" style={{ minWidth: 0, overflowWrap: "anywhere" }}>
    <summary style={{ cursor: "pointer", paddingBlock: 12 }}>
      {ru ? "Мои ограничения" : "My restrictions"}{matches(snapshot, props) && " · " + snapshot.items.length}
    </summary>
    {!matches(snapshot, props) ? <p role="status">
      {ru ? "Не удалось проверить ограничения. Обновите страницу сообщества." :
        "Could not verify restrictions. Refresh the community page."}
    </p> : <>
      <small>{ru ? "По данным сообщества на" : "Community records as of"} {date(snapshot.checked_at)}</small>
      {snapshot.items.length === 0 && <p>{ru ? "Действующих ограничений нет" : "No active restrictions"}</p>}
      {snapshot.items.map((item, index) => <article key={index}>
        <h3>{ru ? "Ресурс" : "Resource"} · {item.resource}</h3>
        <p>{ru ? "Ограничены следующие действия" : "Restricted actions"}</p>
        <ul>
          {item.join_blocked && <li>{ru ? "Вступление" : "Joining"}</li>}
          {item.messages_blocked && <li>{ru ? "Отправка сообщений" : "Sending messages"}</li>}
          {item.media_blocked && <li>{ru ? "Отправка медиа" : "Sending media"}</li>}
        </ul>
        <p>{item.until === null ? (ru ? "Срок окончания не указан" : "No end date specified")
          : (ru ? "До " : "Until ") + date(item.until)}</p>
      </article>)}
    </>}
  </details>;
}
