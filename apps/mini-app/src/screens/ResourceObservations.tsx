import { GroupSettings, SecondaryGroup } from "./SecondaryGroup";
import { useEffect, useState } from "react";
import { readResources } from "../api/management";
import type { ResourcesPanelProps } from "./ResourcesPanel";
import type { ManagedResourceItem } from "../api/types";
import { useI18n } from "../i18n";

export function ResourceObservations({ resources, controls }: {
  controls?: ResourcesPanelProps;
  resources: readonly ManagedResourceItem[];
}) {
  const { locale, formatUtcDateTime } = useI18n();
  const ru = locale === "ru";
  const unknown = ru ? "Нет данных" : "Unknown";
  const permission = (value: boolean | null) =>
    value === true ? (ru ? "Да" : "Yes") : value === false ? (ru ? "Нет" : "No") : unknown;

  return (
    <div className="stack-md" data-testid="resources-list">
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
            <strong>{item.name}</strong>
            <span>
              {kind}
              {item.role === "PRIMARY" && (ru ? " · Основной ресурс" : " · Primary")}
            </span>
            <small>{observed
              ? (ru ? "На момент проверки " : "As checked on ") + formatUtcDateTime(date)
              : (ru ? "Нет подтверждённой проверки" : "No verified observation")}</small>
            <div>{ru ? "Присутствие бота" : "Bot presence"} — {observed && item.is_administrator === true
              ? (ru ? "Подтверждено" : "Confirmed")
              : (ru ? "Не подтверждено" : "Unconfirmed")}</div>
            <div>{ru ? "Администратор" : "Administrator"} — {observed ? permission(item.is_administrator) : unknown}</div>
            <div>{ru ? "Приглашение участников" : "Invite members"} — {observed ? permission(item.can_invite_users) : unknown}</div>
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

export function ProjectResources({ tenantId, communityId, onResourcesChanged }: ResourcesPanelProps) {
  const ru = useI18n().locale === "ru";
  const [revision, setRevision] = useState(0);
  const [items, setItems] = useState<readonly ManagedResourceItem[] | null>();
  useEffect(() => {
    let current = true;
    readResources(tenantId).then(({ result }) => {
      if (current) setItems(result.items.filter(item =>
        communityId && item.community_id === communityId));
    }).catch(() => {
      if (current) setItems(null);
    });
    return () => { current = false; };
  }, [tenantId, communityId, revision]);

  const controls = items?.some(item => item.role === "PRIMARY" && item.state === "ACTIVE" &&
    item.is_administrator === true && item.can_invite_users === true) ? {
      tenantId, communityId, onResourcesChanged: () => {
        setItems(undefined);
        setRevision(value => value + 1);
        return onResourcesChanged?.();
      },
    } : undefined;

  return (
    <section className="stack-md" data-testid="resources-panel">
      <h2>{ru ? "Ресурсы проекта" : "Project resources"}</h2>
      <p>{ru
        ? "Здесь видны последние сохранённые проверки. Обновление списка не запрашивает права у Telegram."
        : "These are saved checks. Refreshing the list does not query Telegram for permissions."}</p>
      <button type="button" className="setup-tab" disabled={items === undefined}
        onClick={() => { setItems(undefined); setRevision(value => value + 1); }}>
        {ru ? "Обновить сведения" : "Refresh saved results"}
      </button>
      {items && !controls && <p>{ru
        ? "Чтобы добавить ресурс, активируйте основную группу или супергруппу. Бот должен быть администратором с правом приглашать участников."
        : "To add a resource, activate the primary group or supergroup with the bot as an administrator allowed to invite members."}</p>}
      {controls && <SecondaryGroup {...controls} />}
      <div aria-live="polite">
        {items === undefined ? (ru ? "Загрузка…" : "Loading…")
          : items === null ? (ru ? "Не удалось загрузить ресурсы" : "Unable to load resources")
          : items.length === 0 ? (ru ? "Нет ресурсов" : "No resources")
          : <ResourceObservations resources={items} controls={controls} />}
      </div>
    </section>
  );
}
