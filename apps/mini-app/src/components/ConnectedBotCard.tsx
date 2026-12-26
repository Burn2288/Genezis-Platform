import type { BotBindingItem, ManagedResourceItem } from "../api/types";

type Props = {
  en: boolean;
  binding: BotBindingItem;
  bindings: readonly BotBindingItem[];
  resources: readonly ManagedResourceItem[];
};

function bindingLabel(state: string, en: boolean) {
  switch (state) {
    case "ACTIVE":
      return en ? "Connected" : "Подключён";
    case "STAGED":
      return en ? "Awaiting activation" : "Ожидает активации";
    default:
      return en ? "Status unknown" : "Состояние неизвестно";
  }
}

function observation(state: string, en: boolean) {
  switch (state) {
    case "CONFIRMED":
      return en ? "Confirmed by Telegram" : "Подтверждено в Telegram";
    case "OBSERVED_ONLY":
      return en
        ? "Last observation only. Live status is unavailable."
        : "Показаны данные последней проверки. Текущий статус в Telegram неизвестен.";
    case "UNVERIFIED":
      return en ? "Not yet verified in Telegram" : "В Telegram пока не проверено";
    default:
      return en ? "Telegram status unknown" : "Статус в Telegram неизвестен";
  }
}

export function ConnectedBotCard({ en, binding, bindings, resources }: Props) {
  // Only explicit primary-resource links identify a bot. Community membership
  // and a shared custody receipt do not establish a resource association.
  const linked = bindings.filter(b =>
    b.project_id === binding.project_id && b.bot_id === binding.bot_id &&
    (b.binding_state === "ACTIVE" || b.binding_state === "STAGED"),
  );
  const primaryName = resources.find(r => r.resource_id === binding.primary_resource_id)?.name?.trim();
  const checked = Date.parse(binding.checked_at ?? "");
  return (
    <article data-testid="connected-bot" style={{ overflowWrap: "anywhere" }}>
      <h3>{en ? "Bot" : "Бот"}{primaryName && <> · <bdi>{primaryName}</bdi></>}</h3>
      <strong data-testid="bot-binding-state">{bindingLabel(binding.binding_state, en)}</strong>
      <div className="text-sm">
        {observation(binding.external_state, en)}
        {Number.isFinite(checked) && (
          <div>
            {en ? "Last check" : "Последняя проверка"} ·{" "}
            <time dateTime={binding.checked_at ?? undefined}>
              {new Date(checked).toLocaleString(en ? "en-GB" : "ru-RU", {
                dateStyle: "short", timeStyle: "short",
              })}
            </time>
          </div>
        )}
      </div>
      <details>
        <summary style={{ paddingBlock: 12, cursor: "pointer" }}>
          {en ? "Linked resources" : "Связанные ресурсы"} · {linked.length}
        </summary>
        <p className="text-sm">{en ? "Bot ID" : "ID бота"} · <bdi>{binding.bot_id}</bdi></p>
        <ul data-testid="bot-resources" className="stack-sm" style={{ paddingInlineStart: 20 }}>
          {linked.map(link => {
            const resource = resources.find(r => r.resource_id === link.primary_resource_id);
            const kind = resource?.resource_type === "CHANNEL"
              ? (en ? "Channel" : "Канал")
              : resource?.kind === "TELEGRAM_SUPERGROUP" ? (en ? "Supergroup" : "Супергруппа")
              : (en ? "Group" : "Группа");
            return (
              <li key={link.binding_id}>
                {resource
                  ? <>{kind} · <bdi>{resource.name}</bdi></>
                  : (en ? "Resource unavailable" : "Ресурс недоступен")}
                <div className="text-sm">{bindingLabel(link.binding_state, en)}</div>
              </li>
            );
          })}
        </ul>
      </details>
    </article>
  );
}
