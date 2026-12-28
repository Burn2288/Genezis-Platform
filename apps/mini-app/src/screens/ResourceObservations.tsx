import { GroupSettings, SecondaryGroup } from "./SecondaryGroup";
import { useEffect, useState } from "react";
import { ResourceDisconnect } from "./ResourceDisconnect";
import { useSession } from "../state/sessionContext";
import { listBindings, readResources } from "../api/management";
import type { ResourcesPanelProps } from "./ResourcesPanel";
import type { BotBindingItem, ManagedResourceItem } from "../api/types";
import { useI18n } from "../i18n";

export function ResourceObservations({ resources, controls }: {
  controls?: ResourcesPanelProps;
  resources: readonly ManagedResourceItem[];
}) {
  const { locale } = useI18n();
  const ru = locale === "ru";
  const unknown = ru ? "Нет данных" : "Unknown";
  const permission = (value: boolean | null) =>
    value === true ? (ru ? "Да" : "Yes") : value === false ? (ru ? "Нет" : "No") : unknown;

  return (
    <div className="s3-register" data-testid="resources-list">
      {resources.map((item) => {
        // Synthetic verification also sets rights. Only project dated live observations.
        const date = item.observed_at;
        const observed = date && Date.parse(date) <= Date.now() &&
          item.evidence_id?.trim() && item.provider_chat_id?.trim() &&
          item.reason_code === "LIVE_TELEGRAM_ADMIN_OBSERVED" &&
          (item.state === "VERIFIED" || item.state === "ACTIVE");
        const kind = !observed || item.kind === "UNVERIFIED_TELEGRAM"
          ? (ru ? "Тип не подтверждён" : "Type unconfirmed")
          : item.kind === "TELEGRAM_SUPERGROUP" ? (ru ? "Супергруппа" : "Supergroup")
          : item.resource_type === "GROUP" ? (ru ? "Группа" : "Group")
          : item.resource_type === "CHANNEL" ? (ru ? "Канал" : "Channel")
          : (ru ? "Ресурс" : "Resource");
        return (
          <article key={item.resource_id} className="at-box stack-sm"
            style={{ padding: 12, overflowWrap: "anywhere" }}>
            <div className="s3-heading"><strong><bdi>{item.name}</bdi></strong>
            <small className="r6-meta">
              {kind}
              {item.role === "PRIMARY" && (ru ? " · Основной ресурс" : " · Primary")}
            </small></div>
            <div className="s3-saved-check">
              <div className="s3-check-heading">
                <strong>{observed
                  ? (ru ? "Проверено" : "Verified")
                  : (ru ? "Нет подтверждённой проверки" : "No verified check")}</strong>
                {observed && date && <time dateTime={date}>{new Date(date).toLocaleString(ru ? "ru-RU" : "en-GB", {
                  dateStyle: "short", timeStyle: "short",
                })}</time>}
              </div>
              <dl>
                <div>
                  <dt>{ru ? "Бот в чате" : "Bot in chat"}</dt>
                  <dd>{observed && item.is_administrator === true
                    ? (ru ? "Да" : "Yes") : (ru ? "Не подтверждено" : "Unconfirmed")}</dd>
                </div>
                <div>
                  <dt>{ru ? "Администратор" : "Admin"}</dt>
                  <dd>{observed ? permission(item.is_administrator) : unknown}</dd>
                </div>
                <div>
                  <dt>{ru ? "Приглашение участников" : "Invite members"}</dt>
                  <dd>{observed ? permission(item.can_invite_users) : unknown}</dd>
                </div>
              </dl>
            </div>
            {controls && item.role === "SECONDARY" &&
              (item.resource_type === "GROUP" || item.resource_type === "CHANNEL") &&
              (item.state === "STAGED" || item.state === "VERIFIED") &&
              <SecondaryGroup {...controls} resource={item} />}
            {controls && item.resource_type === "GROUP" && observed &&
              <GroupSettings {...controls} resource={item} />}
          </article>
        );
      })}
    </div>
  );
}

export function ProjectResources({ tenantId, communityId, onResourcesChanged, selectedId }: ResourcesPanelProps) {
  const ru = useI18n().locale === "ru";
  const { sessionId, subjectId } = useSession();
  const [adding, add] = useState(false);
  const [revision, setRevision] = useState(0);
  const scope = JSON.stringify([sessionId, subjectId, tenantId, communityId, revision]);
  const [snapshot, setSnapshot] = useState<{
    scope: string;
    resources: readonly ManagedResourceItem[] | null;
    bindings?: readonly BotBindingItem[];
  }>();
  useEffect(() => {
    let current = true;
    Promise.all([readResources(tenantId), listBindings(tenantId).catch(() => undefined)])
      .then(([resources, bindings]) => {
        if (current) setSnapshot({ scope, resources: resources.result.items, bindings: bindings?.result.items });
      }).catch(() => {
        if (current) setSnapshot({ scope, resources: null });
      });
    return () => { current = false; };
  }, [tenantId, scope]);

  const all = snapshot?.scope === scope ? snapshot.resources : undefined;
  const items = all?.filter(item => communityId && item.community_id === communityId) ?? all;
  const visible = selectedId ? items?.filter(r => r.resource_id === selectedId) : items;
  const primary = items?.find(item => item.role === "PRIMARY" && item.state === "ACTIVE");
  const links = snapshot?.bindings?.filter(b => b.project_id === tenantId &&
    b.primary_resource_id === primary?.resource_id);
  const active = links?.filter(b => b.binding_state === "ACTIVE");
  const disconnected = !!primary && !!links?.length && links.every(b => b.binding_state === "DISABLED");
  const refresh = () => setRevision(value => value + 1);
  const changed = () => {
    add(false);
    refresh();
    return onResourcesChanged?.();
  };
  const controls = !disconnected && primary?.is_administrator && primary.can_invite_users
    ? { tenantId, communityId, onResourcesChanged: changed } : undefined;

  if (adding && controls && !selectedId) return <section data-r4-level="add-resource" className="r4-form s3-scope">
    <button className="r4-back" data-r4-back onClick={() => add(false)}>← {ru ? "Ресурсы проекта" : "Project resources"}</button>
    <SecondaryGroup {...controls} />
  </section>;
  return (
    <section className="stack-md s3-scope" data-testid="resources-panel">
      <h2>{ru ? "Ресурсы проекта" : "Project resources"}</h2>
      <details>
        <summary style={{ cursor: "pointer", minHeight: 44, paddingBlock: 10 }}>{ru ? "Как добавить бота и проверить права" : "How to add the bot and check permissions"}</summary>
        <ol>
          <li>{ru
            ? "В Telegram откройте основную группу и нажмите на её название → Изменить → Администраторы → Добавить администратора. Найдите бота по @имени."
            : "In Telegram, open the primary group and tap its name → Edit → Administrators → Add Admin. Find the bot by @username."}</li>
          <li>{ru
            ? "Разрешите боту приглашать участников и сохраните изменения."
            : "Enable Invite Users for the bot and save."}</li>
          <li>{ru
            ? "В «Группа и бот» на шаге 4 укажите ID чата или вставьте ссылку на сообщение из закрытой супергруппы. Нажмите «Проверить права бота»."
            : "In “Group and bot” at step 4, enter the chat ID or paste a private supergroup message link. Select “Check bot permissions”."}</li>
        </ol>
      </details>
      <p>{ru
        ? "Здесь видны последние сохранённые проверки. Обновление списка не запрашивает права у Telegram."
        : "These are saved checks. Refreshing the list does not query Telegram for permissions."}</p>
      <button type="button" className="r4-secondary" disabled={items === undefined}
        onClick={refresh}>
        {ru ? "Обновить сохранённые сведения" : "Refresh saved information"}
      </button>
      {disconnected && <p role="status">{ru
        ? "Привязка отключена в проекте. Текущий статус в Telegram неизвестен."
        : "Binding disabled locally. Current Telegram status unknown."}</p>}
      {primary && !disconnected && all && all.length > 1 && <p>{ru
        ? "Отдельное отключение группы или канала недоступно. Отключение общей привязки затронет другие ресурсы."
        : "Individual disconnection is unavailable. Disconnecting the shared binding affects other resources."}</p>}
      {items && !controls && !disconnected && <p>{ru
        ? "Чтобы добавить ресурс, активируйте основную группу или супергруппу. Бот должен быть администратором с правом приглашать участников."
        : "To add a resource, activate the primary group or supergroup with the bot as an administrator allowed to invite members."}</p>}
      {controls && !selectedId && <button className="r4-primary" onClick={() => add(true)}>
        {ru ? "Добавить ресурс" : "Add resource"}</button>}
      <div aria-live="polite">
        {items === undefined ? (ru ? "Загрузка…" : "Loading…")
          : items === null ? (ru ? "Не удалось загрузить ресурсы" : "Unable to load resources")
          : selectedId && !visible?.length ? (ru ? "Ресурс недоступен" : "Resource unavailable")
          : items.length === 0 ? (ru ? "Нет ресурсов" : "No resources")
          : <ResourceObservations resources={visible ?? []} controls={controls} />}
      </div>
      {primary && (!selectedId || selectedId === primary.resource_id) && all?.length === 1 && active?.length === 1 &&
        <details className="r4-card"><summary>{ru ? "Отключение" : "Disconnect"}</summary><ResourceDisconnect key={scope} resource={primary} binding={active[0]} refresh={changed} /></details>}
    </section>
  );
}
