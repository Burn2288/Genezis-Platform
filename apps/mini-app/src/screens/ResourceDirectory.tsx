import { useState } from "react";
import { R3Row } from "../components/R3";
import type { BotBindingItem, ManagedResourceItem } from "../api/types";
import { ResourceLinks, type LinkItem } from "../components/ResourceLinks";
import { useI18n } from "../i18n";
import { useHome } from "../state/homeContext";

type Props = {
  resources: readonly ManagedResourceItem[] | null;
  bindings: readonly BotBindingItem[] | null;
  onOpenRules?: (botId: string) => void;
  manageGroups: (id?: string) => void;
  selected?: string;
  select: (id?: string) => void;
  manageBot?: () => void;
  connectBot?: () => void;
  partial: boolean;
};

export function ResourceDirectory({resources, bindings, onOpenRules, manageGroups, manageBot, connectBot, partial, selected, select}: Props) {
  const { locale } = useI18n();
  const home = useHome();
  const [query, search] = useState("");
  const ru = locale === "ru";
  const t = (a: string, b: string) => ru ? a : b;
  const state = (s: string) => ({
    ACTIVE: t("Активно", "Active"), STAGED: t("Настройка", "In setup"),
    VERIFIED: t("Проверено", "Verified"), DISABLED: t("Отключено", "Disabled"),
    REJECTED: t("Проверка не пройдена", "Check failed"),
  }[s] ?? t("Статус неизвестен", "Status unknown"));
  function permission(code: string) {
    switch (code.toLowerCase()) {
      case "invite":
      case "can_invite_users": return t("Приглашать участников", "Invite members");
      case "is_administrator": return t("Администратор", "Administrator");
      case "can_delete_messages": return t("Удалять сообщения", "Delete messages");
      case "can_restrict_members": return t("Ограничивать участников", "Restrict members");
      case "can_manage_chat": return t("Управлять чатом", "Manage chat");
      case "can_post_messages": return t("Публиковать сообщения", "Post messages");
      case "can_edit_messages": return t("Редактировать сообщения", "Edit messages");
      case "can_pin_messages": return t("Закреплять сообщения", "Pin messages");
      case "can_promote_members": return t("Назначать администраторов", "Promote members");
      case "can_change_info": return t("Менять сведения о чате", "Change chat info");
      case "can_manage_topics": return t("Управлять темами", "Manage topics");
      default: return t("Неизвестное право", "Unknown permission") + " (" + code + ")";
    }
  }
  const links = bindings?.filter(b => b.binding_state === "ACTIVE" || b.binding_state === "STAGED");
  const ids = new Set(bindings?.map(b => b.bot_id));
  const enabled = new Set(links?.filter(b => b.binding_state === "ACTIVE").map(b => b.bot_id));
  const rules = onOpenRules && ["rule.read","rule.preview","rule.draft","rule.publish"]
    .some(action => home.hasPermittedAction(action)) ? onOpenRules : undefined;
  const bots: LinkItem[] | null = bindings && Array.from(ids, id => {
    const rows = links?.filter(b => b.bot_id === id) ?? [];
    const related = rows.map(b => resources?.find(r => r.resource_id === b.primary_resource_id)?.name
      || t("Название недоступно", "Name unavailable"));
    const rights = [...new Set(rows.flatMap(b => b.rights ?? []).map(permission))];
    return {
      id, name: t("Бот ", "Bot ") + id,
      status: t("Привязка", "Binding") + " · " +
        state(enabled.has(id) ? "ACTIVE" : rows[0]?.binding_state ?? bindings.find(b => b.bot_id === id)!.binding_state),
      detail: [
        t("Права привязки", "Binding permissions") + " · " + (rights.join(", ") || t("нет сведений", "unavailable")),
        t("Связанные ресурсы", "Linked resources") + " · " + related.length,
      ].join("\n"),
      related,
      action: enabled.has(id) && rules ? {label:t("Правила бота", "Bot rules"), run:() => rules(id)} : undefined,
    };
  });
  const groups = resources?.map(r => {
    const observed = r.observed_at && Date.parse(r.observed_at) <= Date.now() &&
      r.evidence_id?.trim() && r.provider_chat_id?.trim() && r.reason_code === "LIVE_TELEGRAM_ADMIN_OBSERVED" &&
      (r.state === "VERIFIED" || r.state === "ACTIVE");
    const flag = (v: boolean | null) => !observed || typeof v !== "boolean"
      ? t("не проверено", "unverified") : v ? t("да", "yes") : t("нет", "no");
    return {
      id:r.resource_id, name:r.name,
      status:(r.resource_type === "CHANNEL" ? t("Канал","Channel") :
        r.kind === "TELEGRAM_SUPERGROUP" ? t("Супергруппа","Supergroup") :
        r.resource_type === "GROUP" ? t("Группа","Group") : t("Ресурс","Resource")) + " · " + state(r.state),
      detail:[t("Администратор", "Administrator") + " · " + flag(r.is_administrator),
        t("Приглашение участников", "Invite members") + " · " + flag(r.can_invite_users)].join("\n"),
      related:links?.filter(b => b.primary_resource_id === r.resource_id).map(b => t("Бот ", "Bot ") + b.bot_id),
    };
  }) ?? null;
  const bot = bots?.find(b => b.id === selected);
  if (bot) {
    const linked = groups?.filter(g => links?.some(b => b.bot_id === bot.id && b.primary_resource_id === g.id));
    const primary = resources?.some(r => r.role === "PRIMARY" && linked?.some(g => g.id === r.resource_id));
    return <section data-r4-level="bot" className="r4-section s3-scope">
      <button data-r4-back className="r4-back" onClick={() => select(undefined)}>← {t("Боты и группы","Bots and groups")}</button>
      <h2>{bot.name}</h2>
      <section className="r4-card">
        <strong>{bot.status}</strong>
        <p style={{whiteSpace:"pre-line"}}>{bot.detail}</p>
        {primary && manageBot && <button className="r4-primary" onClick={manageBot}>
          {t("Подключение и команды", "Connection and commands")}</button>}
        {bot.action && <button className="r4-secondary" onClick={bot.action.run}>{bot.action.label}</button>}
      </section>
      <h3>{t("Настройки групп и каналов","Group and channel settings")}</h3>
      <div className="s3-register">{linked?.map(g => <R3Row key={g.id} icon="chat" title={g.name} detail={g.status}
        onClick={() => manageGroups(g.id)} />)}</div>
      {!linked && <p role="status">{t("Данные о ресурсах недоступны", "Resource data unavailable")}</p>}
      {linked?.length === 0 && <p>{t("Нет подтверждённых связей","No confirmed links")}</p>}
    </section>;
  }
  return <>
    {partial && <p role="status">{t("Показана часть подключений.", "Only some connections are shown.")}</p>}
    <ResourceLinks query={query} search={search} locale={locale} bots={bots} groups={groups}
      onOpenBot={select} onAddBot={connectBot} onOpenGroup={manageGroups} onAddGroup={resources ? () => manageGroups() : undefined}/>
    <small>{t("Показаны сохранённые проверки. Статистика и наследование настроек по каждому ресурсу недоступны.",
      "Showing saved checks. Per-resource analytics and inherited settings are unavailable.")}</small>
  </>;
}
