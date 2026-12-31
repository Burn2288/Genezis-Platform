import "./R85Admin.css";
import { AdminHelp } from "./AdminHelp";
import { R81Help } from "./R81Help";
import "./R81Header.css";
import { type StatsPeriod, type StatsReply, statsParams, matchesPeriod, periodLabel } from "./R81Series";
import { createOverview } from "./R7Overview";
import { AdminPlanScope } from "./PlansEntitlementsPanel";
import { R3Icon, R3Row, R3Title } from "./R3";
import "./PlatformR3.css";
import "./Admin51.css";
import "./S2R6.css";
import "./S2R61.css";
import "./R7Registry.css";
import "./R82Journal.css";
import "./R82Registry.css";
import { SafeDialog } from "./SafeDialog";
import type { ReactNode as R82Node } from "react";
import { R7Filter, R7Copy, useR7Return } from "./R7Registry";
import { PlatformSettings } from "./PlatformSettings";
import { PlatformOp } from "./PlatformOp";
import { useHome } from "../state/homeContext";
import { PlansView, UserCardTestPlan } from "../screens/PlansView";
import { fetchPortalProjection, replySupportTicket } from "../api/portal";
import { cancelOperation, reconcileOperation } from "../api/entry";
import { readDiagnostics } from "../api/management";
import type { DiagnosticsReadResult } from "../api/types";
import { useI18n } from "../i18n";
import { PlatformSupport } from "./PlatformSupport";
import { useDraft } from "./sessionDraft";
import { useEffect, useRef, useState } from "react";
import { callContract, newRequestId } from "../api/client";
import { useSession } from "../state/sessionContext";

// Only static interface strings are translated. User and project data stay verbatim.
const english = {
  "Сервер не подтвердил фильтр периода. Возможно, эта версия сервера не поддерживает отбор по периоду. Выберите «Все даты».": "The server did not confirm the period filter. This server version may not support period filters. Select All dates.",
  "Назад": "Back",
  "← Назад": "← Back",
  "Открыть владельца": "Open owner",
  "Открыть группу": "Open group",
  "Журнал проекта": "Project history",
  "Карточка бота недоступна. Проверьте ресурсы проекта.": "Bot details unavailable. Check the project resources.",
  "Открыть ресурс": "Open resource",
  "Открыть автора": "Open actor",
  "Открыть получателя": "Open recipient",
  "Объект недоступен.": "Object unavailable.",
  "Боты": "Bots",
  "Привязки": "Bindings",
  "Группы": "Groups",
  "Каналы": "Channels",
  "Группы и каналы": "Groups and channels",
  "К группам и каналам": "Back to groups and channels",
  "Тип ресурса": "Resource type",
  "Все типы": "All types",
  "Проект —": "Project —",
  "права администратора": "administrator privileges",
  "Боты платформы": "Platform bots",
  "Доступные привязки ботов": "Accessible bot bindings",
  "Нет доступных привязок.": "No accessible bindings.",
  "Открыть карточку бота": "Open bot details",
  "Карточка бота": "Bot details",
  "К списку ботов": "Back to bots",
  "Поиск по точному ID бота": "Exact bot ID",
  "Все доступные привязки этого бота": "All accessible bindings for this bot",
  "Сохранённый результат проверки —": "Stored check result —",
  "Только наблюдение": "Observation only",
  "Не проверено": "Unverified",
  "Последняя проверка —": "Last check —",
  "Код бота —": "Bot ID —",
  "Код привязки —": "Binding ID —",
  "История привязки": "Binding history",
  "Привязка создана —": "Binding created —",
  "Активация —": "Activation —",
  "Последнее обновление —": "Last update —",
  "Статус в системе не подтверждает доступность бота.": "The stored status does not confirm bot availability.",
  "История операций проекта": "Project operation history",
  "Код операции —": "Operation ID —",
  "Диагностика проекта": "Project diagnostics",
  "Диагностика операции": "Operation diagnostics",
  "Закрыть диагностику": "Close diagnostics",
  "Нет диагностических записей.": "No diagnostic entries.",
  "Локальное состояние —": "Local state —",
  "Внешнее состояние —": "External state —",
  "Диагностика недоступна.": "Diagnostics unavailable.",
  "Выполнено": "Succeeded",
  "Группа": "Group",
  "Канал": "Channel",
  "Ресурс —": "Resource —",
  "Статус привязки бота —": "Bot binding in the system —",
  "Политика входа —": "Entry policy —",
  "Строгий режим": "Strict mode",
  "Гибкий режим": "Flexible mode",
  "опубликована": "published",
  "черновик": "draft",
  "снята с публикации": "retired",
  "Проверка прав —": "Permissions checked —",
  "Срок проверки истёк": "Verification expired",
  "Права при проверке —": "Permissions when checked —",
  "приглашение участников": "invite members",
  "ограничение участников": "restrict members",
  "удаление сообщений": "delete messages",
  "публикация сообщений": "post messages",
  "из перечисленных нет": "none of the listed permissions",
  "Владелец проекта (точный идентификатор)": "Project owner (exact ID)",
  "Карточка проекта": "Project details",
  "Код проекта —": "Project ID —",
  "Команда проекта": "Project team",
  "Действующих участников нет.": "No active members.",
  "Владелец": "Owner",
  "Модератор": "Moderator",
  "Участник": "Member",
  "Скрыть команду": "Hide team",
  "Поиск по всей истории": "Search all history",
  "С даты (UTC)": "From date (UTC)",
  "По дату включительно (UTC)": "Through date (UTC)",
  "Автор (точный идентификатор)": "Actor (exact ID)",
  "Получатель (точный идентификатор)": "Recipient (exact ID)",
  "Применить фильтры": "Apply filters",
  "Сбросить поиск по истории": "Clear history search",
  "Событий по запросу нет.": "No matching events.",
  "Последние события": "Recent events",
  "До пяти последних записей журнала за всё время.": "Up to five latest audit entries across all dates.",
  "← К последним событиям": "← Back to recent events",
  "Карточка события": "Event details",
  "Номер события —": "Event number —",
  "Версия записи —": "Record version —",
  "По загруженным записям": "Within loaded entries",
  "Проверка назначений": "Review access changes",
  "Обработка обращений поддержки": "Handle support tickets",
  "Можно читать обращения в GENEZIS, отвечать и менять их статус. Требуется просмотр реестра.": "Read, reply to and update GENEZIS tickets. Requires registry access.",
  "С правом просмотра истории можно отмечать события проверенными, кроме своих действий и изменений своих прав.": "With history access, mark events as reviewed except your own actions and changes to your own permissions.",
  "Отметить проверенным": "Mark as reviewed",
  "Проверил сотрудник —": "Reviewed by",
  "Отметка не меняет права администратора.": "A review does not change admin permissions.",
  "Проекты можно просматривать в реестре. Для управления нужны права в проекте.": "Projects are visible in the registry. Managing them requires project permissions.",
  "Для обработки обращений внутри проекта нужны отдельные права в этом проекте.": "Handling tickets within a project requires separate permissions in that project.",
  "Настройки платформы доступны только для просмотра.": "Platform settings are read-only.",
  "Просмотр реестра": "View registry",
  "Просмотр истории": "View history",
  "Можно просматривать обзор и сведения о пользователях, сотрудниках, проектах и ресурсах.": "View the overview and details of users, staff, projects and resources.",
  "Открывает историю назначений. Для журнала проекта нужен также просмотр реестра.": "View admin access history. Project logs also require registry access.",
  "Действует": "Active",
  "Приостановлен": "Suspended",
  "Отозван": "Revoked",
  "Назначить": "Assign",
  "Изменить права": "Edit permissions",
  "Приостановить": "Suspend",
  "Возобновить": "Resume",
  "Отозвать": "Revoke",
  "Срок входа истёк. Откройте приложение снова.": "Your session expired. Reopen the app.",
  "Доступ не подтверждён. Проверьте свои права и идентификатор пользователя.": "Access denied. Check your permissions and the user ID.",
  "Запись уже изменилась. Загрузите актуальную версию.": "This record has changed. Refresh to see the latest version.",
  "Проверьте идентификатор и выбранные права.": "Check the user ID and selected permissions.",
  "Не удалось подтвердить результат. Обновите данные перед повторной попыткой.": "Could not confirm the result. Refresh before trying again.",
  "Изменения сохранены.": "Changes saved.",
  "Управление платформой": "Manage platform",
  "Аудит платформы": "Platform audit",
  "← В личное пространство": "← Personal workspace",
  "Обзор платформы": "Platform overview",
  "Пользователи платформы": "Platform users",
  "Проекты платформы": "Platform projects",
  "Реестр": "Registry",
  "История": "History",
  "Обновить данные": "Refresh",
  "Обновляем данные…": "Refreshing…",
  "Назначить администратором подтверждённого пользователя": "Grant admin access to verified user",
  "Выбрать из подтверждённых пользователей": "Choose a verified user",
  "Идентификатор пользователя": "User ID",
  "Пользователь уже в реестре. Выберите его запись.": "This user is already in the registry. Select their record.",
  "Владелец не может назначить себя.": "Owners cannot grant themselves access.",
  "Укажите внутренний идентификатор пользователя, который уже вошёл через Telegram. Сервер проверит привязку.": "Enter the internal ID of a user who has signed in via Telegram. The server will verify the link.",
  "Выберите хотя бы одно право": "Select at least one permission",
  "Доступ будет отозван. Для возврата потребуется новое назначение.": "Access will be revoked. Restoring it requires a new assignment.",
  "Доступ будет закрыт до возобновления.": "Access will be suspended until you resume it.",
  "Пользователь снова получит ранее назначенные права.": "The user will regain their previous permissions.",
  "Администратор сможет только просматривать выбранные разделы.": "This admin will have read-only access to the selected sections.",
  "Подтвердить": "Confirm",
  "Отмена": "Cancel",
  "Администраторы": "Admins",
  "Назначить администратора": "Add admin",
  "В реестре пока нет назначений.": "No admins have been assigned yet.",
  "Не удалось проверить принадлежность проектов.": "Could not verify project ownership.",
  "Активен": "Active",
  "Подготовка": "Draft",
  "Подтверждено": "Verified",
  "Отключён": "Disabled",
  "Ошибка": "Failed",
  "В ожидании": "Pending",
  "Завершено": "Completed",
  "Проекты пользователя": "User projects",
  "Все проекты": "All projects",
  "К карточке пользователя": "Back to user details",
  "Владелец —": "Owner —",
  "Ресурсы": "Resources",
  "Журнал": "Activity log",
  "Поиск по названию, коду или статусу": "Search by name, code or status",
  "Найти": "Search",
  "Загружаем…": "Loading…",
  "Обновить": "Refresh",
  "Найдено записей — ": "Records found — ",
  "Записей нет": "No records",
  "Создан — ": "Created — ",
  "Дата создания не указана": "Creation date unavailable",
  "Активирован —": "Activated —",
  "Открыть проект": "Open project",
  "Предыдущая страница": "Previous page",
  "Следующая страница": "Next page",
  "Подтверждённые пользователи": "Verified users",
  "Активные администраторы": "Active admins",
  "Приостановленные назначения": "Suspended assignments",
  "Отозванные назначения": "Revoked assignments",
  "Активные проекты": "Active projects",
  "Черновики проектов": "Project drafts",
  "Отменить операцию": "Cancel operation",
  "Сверить результат": "Reconcile result",
  "В очереди": "Queued",
  "Выполняется": "Running",
  "Отменена": "Cancelled",
  "Результат неизвестен": "Outcome unknown",
  "Отмена возможна только до отправки. Подтвердить отмену?": "Only unsent operations can be cancelled. Confirm cancellation?",
  "Сверить по сохранённым наблюдениям без повторной отправки?": "Reconcile using stored observations without resending?",
  "Результат остаётся неизвестным. Повторной отправки не было.": "The outcome remains unknown. Nothing was resent.",
  "Запрос выполнен.": "Request completed.",
  "Операции платформы": "Platform operations",
  "Карточка операции": "Operation details",
  "Открыть операцию": "Open operation",
  "Состояние —": "Status —",
  "Команда —": "Command —",
  "Поиск по коду операции, проекту, ресурсу, команде или статусу": "Search by operation ID, project, resource, command or status",
  "Операции": "Operations",
  "Не удалось загрузить обзор.": "Could not load the overview.",
  "Данные получены": "Updated",
  "Загружаем обзор…": "Loading overview…",
  "Период": "Period",
  "Последние 24 часа": "Last 24 hours",
  "Последние 7 суток": "Last 7 days",
  "Последние 30 суток": "Last 30 days",
  "Новые пользователи": "New users",
  "Активные пользователи": "Active users",
  "Среди подтверждённых пользователей. Активность учитывается по сохранённым сессиям этого приложения.": "Among verified users. Activity is based on retained sessions for this app.",
  "Текущие показатели": "Current totals",
  "Обновить обзор": "Refresh overview",
  "Владелец платформы": "Platform owner",
  "Администратор": "Admin",
  "Пользователь": "User",
  "К списку пользователей": "Back to users",
  "Карточка пользователя": "User details",
  "Вход через Telegram подтверждён": "Telegram sign-in verified",
  "Роль —": "Role —",
  "Доступ администратора —": "Admin access —",
  "не назначен": "not assigned",
  "Статус учётной записи —": "Account status —",
  "подтверждена": "verified",
  "Последняя активность в приложении —": "Last activity in this app —",
  "Введите имя или @адрес, указанный в публичном имени GENEZIS.": "Enter a name or @handle listed in a public GENEZIS name.",
  "Введите Telegram ID, статус или точный @username Telegram. Поиск учитывает подтверждённые входы за последние 5 минут на этом сервере.": "Enter a Telegram ID, status or exact Telegram @username. Search covers verified logins on this server in the last 5 minutes.",
  "История обращений": "Ticket history",
  "Действия пользователя в журнале": "User actions in the audit log",
  "Нет доступных обращений.": "No accessible tickets.",
  "Открыто": "Open",
  "Назначено": "Assigned",
  "Передано выше": "Escalated",
  "Закрыто": "Closed",
  "Открыто повторно": "Reopened",
  "Тарифы и ограничения": "Plans and limits",
  "Найти клиента": "Find a customer",
  "Обновить тарифы и лимиты": "Refresh plans and quotas",
  "Тарифы и лимиты": "Plans and quotas",
  "Действующие проекты во владении пользователя. Указаны расход и лимит каждого проекта.": "Active projects owned by this user. Usage and limits are shown per project.",
  "Нет доступных сведений о тарифах.": "No plan information available.",
  "Тариф по умолчанию": "Default plan",
  "Действующий тариф": "Current plan",
  "Правила": "Rules",
  "Экспорт за сутки": "Daily exports",
  "Связанные боты и группы": "Linked bots and groups",
  "Активные привязки ботов и группы в действующих проектах пользователя.": "Active bot bindings and groups in the user’s active projects.",
  "Доступных связей нет.": "No accessible links.",
  "Бот": "Bot",
  "Участие в других проектах": "Membership in other projects",
  "Нет доступных сведений об участии": "No membership information available",
  "Показаны первые 25 проектов": "Showing the first 25 projects",
  "Известные участники": "Known members",
  "Активные правила": "Active rules",
  "Проблемные подключения": "Problem connections",
  "Открытые обращения": "Open tickets",
  "Уникальные активные участники команд, опубликованные правила, привязки ботов с расхождениями в реестрах и незакрытые обращения. Каждый показатель учитывает только доступные вам данные.": "Unique active team members, published rules, inconsistent bot binding records and unresolved tickets. Each count covers only data you can access.",
  "нет данных": "unavailable",
  "Регистрация —": "Registered —",
  "Проектов во владении —": "Projects owned —",
  "Назначить администратором": "Make admin",
  "Весь реестр · ID, @username Telegram или статус": "All users · ID, Telegram @username or status",
  "Роль на странице": "Role on this page",
  "Сортировка на странице": "Sort this page",
  "Действует, приостановлен, отозван": "Active, suspended, revoked",
  "Сбросить поиск": "Clear search",
  "Загружаем пользователей…": "Loading users…",
  "Повторить": "Retry",
  "Список изменился. Вернитесь на первую страницу.": "The list has changed. Return to the first page.",
  "По запросу ничего не найдено.": "No matches found.",
  "Подтверждённых пользователей пока нет.": "No verified users yet.",
  "Роль": "Role",
  "Все роли": "All roles",
  "Сортировка": "Sort by",
  "Порядок сервера": "Server order",
  "По идентификатору": "User ID",
  "Сначала новые": "Newest first",
  "Больше проектов": "Most projects",
  "На этой странице нет пользователей выбранной роли.": "No users with this role on this page.",
  "Первая страница": "First page",
  "Обновить список": "Refresh list",
  "Администратор назначен": "Admin assigned",
  "Права изменены": "Permissions changed",
  "Доступ приостановлен": "Access suspended",
  "Доступ возобновлён": "Access restored",
  "Доступ отозван": "Access revoked",
  "Даты сотрудника": "Staff dates",
  "Дата назначения —": "Assignment date —",
  "Действия сотрудника": "Staff activity",
  "История действий": "Activity history",
  "Действий пока нет.": "No activity yet.",
  "Автор или получатель": "Changed by or assigned to",
  "Часть идентификатора": "Part of a user ID",
  "Тип действия": "Action type",
  "Все действия": "All actions",
  "Сбросить фильтры": "Clear filters",
  "Автор —": "Changed by —",
  "Получатель —": "Assigned to —",
  "До изменения —": "Before —",
  "После изменения —": "After —",
  "Текущая карточка администратора": "Current admin details",
  "Показать более ранние": "Show earlier entries",
  "Не удалось подтвердить текущие права. Обновите карточку.": "Could not verify current permissions. Refresh the admin details.",
  "← К истории действий": "← Back to activity history",
  "Проверяем реестр…": "Checking registry…",
  "Записи в реестре больше нет.": "This record is no longer in the registry.",
  "Текущий доступ —": "Current access —",
  "Обновить карточку": "Refresh details",
} as const;
type TextKey = keyof typeof english;
type Translate = (key: TextKey) => string;

function usePlatformText() {
  const { locale } = useI18n();
  const t: Translate = (key) => locale === "en" ? english[key] : key;
  return { locale, t };
}

const labels = {
  "registry.read": "Просмотр реестра",
  "audit.read": "Просмотр истории",
  "audit.review": "Проверка назначений",
  "help.process": "Обработка обращений поддержки",
} as const;
const browseRights = ["registry.read", "audit.read"];
const hints = {
  "help.process": "Можно читать обращения в GENEZIS, отвечать и менять их статус. Требуется просмотр реестра.",
  "audit.review": "С правом просмотра истории можно отмечать события проверенными, кроме своих действий и изменений своих прав.",
  "registry.read":
    "Можно просматривать обзор и сведения о пользователях, сотрудниках, проектах и ресурсах.",
  "audit.read":
    "Открывает историю назначений. Для журнала проекта нужен также просмотр реестра.",
} as const;
const states = {
  active: "Действует",
  suspended: "Приостановлен",
  revoked: "Отозван",
} as const;
const actions = {
  grant: "Назначить",
  change: "Изменить права",
  suspend: "Приостановить",
  resume: "Возобновить",
  revoke: "Отозвать",
} as const;
type Operation = keyof typeof actions;
type Admin = {
  display_name?: string;
  subject_id: string;
  rights: string[];
  status: keyof typeof states;
  version: number;
};
type AuditFilter = { actor: string; recipient: string; from: string; through: string };
const allEvents: AuditFilter = { actor: "", recipient: "", from: "", through: "" };
function auditParams(f: AuditFilter) {
  return {
    ...(f.actor && { audit_actor: f.actor }),
    ...(f.recipient && { audit_target: f.recipient }),
    ...(f.from && { from_secs: Date.parse(f.from + "T00:00:00Z") / 1000 }),
    ...(f.through && { until_secs: Date.parse(f.through + "T00:00:00Z") / 1000 + 86400 }),
  };
}

type Event = {
  reviewer?: string | null;
  seq: number;
  actor: string;
  target: string;
  operation: Operation;
  occurred_at: string;
  previous?: Admin | null;
  result: Admin;
};
type Context = {
  support_contacts?: unknown;
  support_default_timezone?: string;
  support_available?: boolean;
  subject_id: string;
  global_owner: boolean;
  rights: string[];
  spaces: { kind: string; project_id?: string }[];
};
const validRights = (v: unknown): v is string[] =>
  Array.isArray(v) && v.every((x) => typeof x === "string");
const validAdmin = (a: Admin) =>
  a &&
  typeof a.subject_id === "string" && (a.display_name === undefined || typeof a.display_name === "string") &&
  Object.hasOwn(states, a.status) &&
  Number.isSafeInteger(a.version) &&
  a.version > 0 &&
  validRights(a.rights) &&
  a.rights.every((r) => Object.hasOwn(labels, r));
function message(error: unknown): TextKey {
  switch ((error as { httpStatus?: number })?.httpStatus) {
    case 401:
      return "Срок входа истёк. Откройте приложение снова.";
    case 403:
      return "Доступ не подтверждён. Проверьте свои права и идентификатор пользователя.";
    case 409:
      return "Запись уже изменилась. Загрузите актуальную версию.";
    case 400:
      return "Проверьте идентификатор и выбранные права.";
    default:
      return "Не удалось подтвердить результат. Обновите данные перед повторной попыткой.";
  }
}
async function request<T>(
  operation: string,
  params: Record<string, unknown> = {},
) {
  // The platform endpoint requires CSRF on reads too.
  return (
    await callContract<T>(
      "FT.platform.admin.v1",
      { request_id: newRequestId("platform"), operation, ...params },
      { mutation: true },
    )
  ).result;
}
export function usePlatform() {
  const { t } = usePlatformText();
  const session = useSession();
  const [context, set] = useState<Context | null>(null);
  const [error, fail] = useState<TextKey | "">("");
  const [revision, bump] = useState(0);
  const reload = () => {
    set(null);
    fail("");
    bump((n) => n + 1);
  };
  useEffect(() => {
    if (!session.authenticated || !session.operatorUI) return;
    let current = true;
    request<Context>("context")
      .then((c) => {
        if (
          !c ||
          c.subject_id !== session.subjectId ||
          typeof c.global_owner !== "boolean" ||
          !validRights(c.rights) ||
          !Array.isArray(c.spaces) ||
          !c.spaces.every((s) => s && typeof s.kind === "string") ||
          !c.spaces.some((s) => s.kind === "personal")
        )
          throw Error();
        if (current) set(c);
      })
      .catch((e) => {
        if (current) fail(message(e));
      });
    const visible = () => {
      if (document.visibilityState === "visible") reload();
    };
    document.addEventListener("visibilitychange", visible);
    return () => {
      current = false;
      document.removeEventListener("visibilitychange", visible);
    };
  }, [
    session.authenticated,
    session.operatorUI,
    session.subjectId,
    session.sessionId,
    revision,
  ]);
  const allowed =
    context?.spaces.some((s) => s.kind === "platform") &&
    context.rights.some((r) => Object.hasOwn(labels, r));
  return { context, allowed, error: error && t(error), reload };
}

type Section = "home" | "staff" | "connections" | "support" | "projectSupport" | "settings" | "log";
type PlatformProps = { context: Context; leave: () => void; refresh: () => void };

export function Platform(props: PlatformProps) {
  const session = useSession();
  return <div className="s2-admin s2r6">
    <PlatformWorkspace key={JSON.stringify([session.sessionKey, props.context.subject_id, props.context.rights,
      props.context.global_owner, props.context.support_available, session.sessionOwner])} {...props} />
  </div>;
}

function PlatformWorkspace({ context, refresh }: PlatformProps) {
  const { t, locale } = usePlatformText();
  const session = useSession();
  const owner =
    context.rights.includes("registry.read") &&
    context.global_owner &&
    session.sessionOwner &&
    context.rights.includes("registry.manage");
  const registry = context.rights.includes("registry.read");
  const audit = context.rights.includes("audit.read");
  const ru = locale === "ru";
  const [section, navigate] = useState<Section>("home");
  const [search, find] = useState("");
  const canHandle = registry && (owner || context.rights.includes("help.process"));
  const [tickets, setTickets] = useState<number>();
  const [waitingOnly, setWaitingOnly] = useState(false);
  const [totals, showTotals] = useState(false);
  const [previous, remember] = useState<Section>("home");
  const [summary, review] = useState(false);
  const top = useRef<HTMLDivElement>(null);
  const origin = useRef(false);
  function openSection(next: Section) {
    navigate(next);
    if (next === "log") void load(true);
    if (next === "staff") void load(false);
  }
  const [planPanel, setPlanPanel] = useState<"catalog"|"limits">();
  const [activePlan, viewActivePlan] = useState(false);
  const [plansOpen, showPlans] = useState(false);
  const [directory, showDirectory] = useState(false);
  const [userPeriod, filterUsers] = useState<"active" | "new">();
  const writing = useRef(false);
  const [resources, showResources] = useState<"" | "GROUP" | "CHANNEL" | null>(null);
  const [days, setDays] = useState<StatsPeriod>(7);
  const [operations, showOperations] = useState(false);
  const [bots, showBots] = useState(false);
  const [browse, showBrowse] = useState<boolean | "ACTIVE" | "STAGED">(false);
  const [history, showHistory] = useState(!registry);
  const [admins, setAdmins] = useState<Admin[]>([]);
  const [adminSearch, searchAdmins] = useState("");
  const [adminStatus, filterAdmins] = useState("");
  const staffQuery = adminSearch.trim().toLowerCase();
  const visibleAdmins = admins.filter(a =>
    (!adminStatus || a.status === adminStatus) &&
    (!staffQuery || a.subject_id.toLowerCase().includes(staffQuery) || a.display_name?.toLowerCase().includes(staffQuery)));
  function clearAdminFilters() {
    searchAdmins("");
    filterAdmins("");
  }
  const [query, setQuery] = useState(allEvents);
  const [events, setEvents] = useState<Event[]>([]);
  const [older, loadingOlder] = useState(false);
  const [olderError, failOlder] = useState<TextKey | "">("");
  const paging = useRef(false);
  const [busy, loading] = useState(false);
  const [error, fail] = useState<TextKey | "">("");
  const [notice, notify] = useState<TextKey | "">("");
  const [more, setMore] = useState(false);
  const [edit, select] = useState<{
    op: Operation;
    row?: Admin;
    candidate?: VerifiedUser;
    label?: string;
  } | null>(null);
  const [savedSubject, showSaved] = useState("");
  const [saved, store] = useDraft("adminRights");
  const [rights, setRights] = useState<string[]>([]);
  function choose(next: string[]) {
    if (!next.includes("registry.read")) next = next.filter(r => r !== "help.process");
    if (!next.includes("audit.read")) next = next.filter((r) => r !== "audit.review");
    review(false);
    setRights(next);
    store(
      JSON.stringify([
        edit?.row?.subject_id ?? edit?.candidate?.subject_id,
        edit?.row?.version ?? edit?.candidate?.version,
        next,
      ]),
    );
  }
  async function load(log: boolean, before?: number, criteria = allEvents) {
    if (paging.current || (log ? !audit : !registry)) return;
    paging.current = true;
    if (before) loadingOlder(true);
    else loading(true);
    failOlder("");
    fail("");
    notify("");
    select(null);
    showSaved("");
    showHistory(log);
    try {
      if (log && audit) {
        const rows = await readAudit(criteria, before);
        setQuery(criteria);
        setEvents((old) => (before ? [...old, ...rows] : rows));
        setMore(rows.length === 100);
      } else if (!log && registry) {
        const result = await request<{ admins: Admin[]; owner_id: string }>(
          "list",
        );
        if (
          !Array.isArray(result.admins) ||
          !result.admins.every(validAdmin) ||
          (owner && result.owner_id !== context.subject_id)
        )
          throw Error();
        setAdmins(result.admins);
      }
    } catch (e) {
      if (before) failOlder(message(e));
      else fail(message(e));
    } finally {
      paging.current = false;
      loadingOlder(false);
      loading(false);
    }
  }
  function openDirectory(period?: "active" | "new") {
    filterUsers(period);
    showDirectory(true);
    if (owner) void load(false);
  }
  function start(op: Operation, row?: Admin, candidate?: VerifiedUser, label?: string) {
    if (
      !owner ||
      busy ||
      writing.current ||
      (!row && !candidate) ||
      (candidate && (op !== "grant" || !eligible(candidate)))
    )
      return;
    showSaved("");
    remember(section);
    navigate("staff");
    review(false);
    allow(undefined);
    policyFailed(false);
    select({ op, row, candidate, label });
    const [subject, version, draft] = saved ? JSON.parse(saved) : [];
    setRights(
      validRights(draft) && draft.every(r => Object.hasOwn(labels, r)) &&
        subject === (row?.subject_id ?? candidate?.subject_id ?? null) &&
        version === (row?.version ?? candidate?.version ?? null)
        ? draft
        : (row?.rights ?? []),
    );
    notify("");
  }
  const permissions = edit?.op === "grant" || edit?.op === "change";
  const [allowed, allow] = useState<string[]>();
  const [policyError, policyFailed] = useState(false);
  useEffect(() => {
    if (!owner || !permissions) return;
    let current = true;
    void request<{ effective: string[]; assignable: string[]; owner_only: string[] }>("permissions")
      .then(({ effective, assignable, owner_only }) => {
        if (!validRights(effective) || !effective.includes("registry.manage") ||
            !validRights(assignable) || !validRights(owner_only)) throw Error();
        const available = Object.keys(labels).filter(r => assignable.includes(r) && !owner_only.includes(r));
        if (current) allow(available.filter(r =>
          (r !== "audit.review" || available.includes("audit.read")) &&
          (r !== "help.process" || available.includes("registry.read"))));
      })
      .catch(() => { if (current) policyFailed(true); });
    return () => { current = false; };
  }, [edit, owner, permissions]);
  const prior = edit?.op === "change" ? edit.row?.rights ?? [] : [];
  const added = rights.filter(r => !prior.includes(r));
  const removed = prior.filter(r => !rights.includes(r));
  const invalidSelection = permissions && (!allowed || !rights.length ||
    !rights.every(r => allowed.includes(r)) || new Set(rights).size !== rights.length ||
    (rights.includes("audit.review") && !rights.includes("audit.read")) ||
    (rights.includes("help.process") && !rights.includes("registry.read")) ||
    (!added.length && !removed.length));
  const describe = (items: string[]) => items.map(r => t(labels[r as keyof typeof labels])).join(", ");
  function eligible(user: VerifiedUser) {
    if (user.global_owner || user.subject_id === context.subject_id)
      return false;
    const prior = admins.find((a) => a.subject_id === user.subject_id);
    return user.admin_status === null
      ? !prior
      : user.admin_status === "revoked" &&
          prior?.status === "revoked" &&
          prior.version === user.version;
  }
  const id =
    edit?.row?.subject_id ?? edit?.candidate?.subject_id ?? "";
  const duplicate = edit?.candidate
    ? !eligible(edit.candidate)
    : !edit?.row && admins.some((a) => a.subject_id === id);
  async function save() {
    if (
      !owner ||
      writing.current ||
      !edit ||
      !summary ||
      busy ||
      !id ||
      duplicate ||
      id === context.subject_id ||
      invalidSelection
    )
      return;
    writing.current = true;
    loading(true);
    try {
      const version = edit.row?.version ?? edit.candidate?.version ?? 0;
      const updated = await request<Admin>(edit.op, {
        target_id: id,
        expected_version: version,
        ...(permissions ? { rights } : {}),
      });
      if (
        !validAdmin(updated) ||
        updated.subject_id !== id ||
        updated.version !== version + 1 ||
        updated.status !==
          (edit.op === "revoke"
            ? "revoked"
            : edit.op === "suspend"
              ? "suspended"
              : "active") ||
        (permissions &&
          (updated.rights.length !== rights.length ||
            !rights.every((r) => updated.rights.includes(r))))
      )
        throw Error();
      const reread = await request<{ admins: Admin[]; owner_id: string }>("list");
      if (reread.owner_id !== context.subject_id || !Array.isArray(reread.admins) ||
          !reread.admins.every(validAdmin) || !reread.admins.some(a => a.subject_id === id &&
            a.version === updated.version && a.status === updated.status && a.rights.length === updated.rights.length &&
            updated.rights.every(r => a.rights.includes(r)))) throw Error();
      setAdmins(reread.admins);
      clearAdminFilters();
      select(null);
      store("");
      showSaved(id);
      notify("Изменения сохранены.");
    } catch (e) {
      select(null);
      fail(message(e));
    } finally {
      showDirectory(false);
      writing.current = false;
      loading(false);
    }
  }
  const root = section === "home" && !directory && !bots && !browse && !operations && resources === null && !edit && !plansOpen;
  useEffect(() => {
    if (!root || totals) origin.current = true;
    if (root && !totals && origin.current) {
      top.current?.scrollIntoView?.({ block: "start" });
      origin.current = false;
    }
  }, [root, totals]);
  const back = (to: Section = "home") => <button data-r4-back className="r4-back r7-back" aria-label={t("Назад")} type="button" disabled={busy || older}
    onClick={() => { if (to === "staff" && history) void load(false); navigate(to); }}>‹</button>;
  useEffect(() => {
    if (!canHandle || !root || totals) return;
    let current = true;
    setTickets(undefined);
    request<{waiting:number}>("platform_help", {input:{action:"count", staff:true}})
      .then(reply => {
        if (current && Number.isSafeInteger(reply.waiting) && reply.waiting >= 0)
          setTickets(reply.waiting);
      }).catch(() => { if (current) setTickets(undefined); });
    return () => { current = false; };
  }, [canHandle, root, totals, context]);
  if (root) {
    const links: [string, string, string, () => void, boolean][] = [
      ["team", ru ? "Пользователи" : "Users", ru ? "Клиенты, проекты и обращения" : "Customers, projects and tickets", () => openDirectory(), registry],
      ["box", ru ? "Проекты" : "Projects", ru ? "Владельцы и подключённые ресурсы" : "Owners and connected resources", () => showBrowse(true), registry],
      ["bot", ru ? "Боты и группы" : "Bots and groups", ru ? "Подключения и права ботов" : "Connections and bot permissions", () => openSection("connections"), registry],
      ["shield", ru ? "Администраторы" : "Administrators", ru ? "Сотрудники платформы и их права" : "Platform staff and permissions", () => openSection("staff"), registry],
      ["chat", ru ? "Поддержка" : "Support", !canHandle ? (ru ? "Обращения проектов" : "Project tickets") : (ru ? "Обращения пользователей" : "User tickets"), () => { setWaitingOnly(false); openSection(!canHandle ? "projectSupport" : "support"); }, registry && (canHandle || context.support_available === true)],
      ["graph", ru ? "Тарифы" : "Plans", ru ? "Каталог, лимиты и квоты" : "Catalog, limits and quotas", () => showPlans(true), registry],
      ["log", ru ? "Журнал действий" : "Activity log", ru ? "История изменений" : "Change history", () => openSection("log"), audit],
      ["set", ru ? "Настройки платформы" : "Platform settings", ru ? "Доступ, тарифы и уведомления" : "Access, plans and notifications", () => openSection("settings"), registry],
    ];
    const term = search.toLocaleLowerCase().trim();
    const matches = links.filter(([icon,title,detail,,allowed]) => {
      const extra = icon === "bot" ? (ru ? "каналы" : "channels") + (audit ? (ru ? " операции" : " operations") : "")
        : icon === "set" ? (ru ? "регистрация лимиты модули" : "registration limits modules") : "";
      return allowed && [title, detail, extra].join(" ").toLocaleLowerCase().includes(term);
    });
    const placeholder = ru ? "Поиск по разделам" : "Search sections";
    return <div ref={top} className={totals ? undefined : "r51 admin51-home"} style={totals ? { display: "contents" } : undefined}>
      {busy && <p role="status">{t("Обновляем данные…")}</p>}
      {!totals && <><div className="s2-line r7-search">
        <input type="search" aria-label={placeholder} placeholder={placeholder} value={search}
          maxLength={96} onChange={e => find(e.target.value)} />
        <R81Help ru={ru} />
      </div>
      </>}
      {registry && !busy && <Overview searching={!!term} audit={audit} days={days} setDays={setDays} totals={totals} showTotals={showTotals}
        openBots={() => showBots(true)} openResources={showResources}
        users={openDirectory} projects={status => showBrowse(status)}
        staff={status => { searchAdmins(""); filterAdmins(status); openSection("staff"); }} operations={() => showOperations(true)}
        support={context.support_available === true ? () => openSection("projectSupport") : undefined} />}
      {!totals && <>
        {matches.length ? <div className="admin51-menu r85-admin-menu">
          {matches.map(([icon,title,detail,onClick]) =>
            <button key={icon} type="button" className="r51-row r6-row" data-section={icon} disabled={busy || older}
              onClick={event => {
                if (icon === "chat" && (event.target as Element).closest(".s6-count")) {
                  setWaitingOnly(true); openSection("support");
                } else onClick();
              }}>
              <span className="s6-icon"><R3Icon name={icon} size={18} /></span>
              <span className="admin51-copy">
                <span className="r51-title">{title}</span>
                <span className="r51-meta" data-r7-hint="">{detail}</span>
              </span>
              {icon === "chat" && canHandle && tickets !== undefined && tickets > 0 &&
                <span className="s6-count" aria-label={t("Открытые обращения") + " · " + tickets}>
                  {tickets.toLocaleString(locale)}
                </span>}
              <R3Icon name="go" size={16} />
            </button>)}
        </div> : <p role="status">{ru ? "Разделы не найдены" : "No sections found"}</p>}
        {registry && audit && !term && <RecentEvents onAll={() => openSection("log")} />}
      </>}
    </div>;
  }
  if (canHandle && section === "support")
    return <>
      <AdminHelp ru={ru} waiting={waitingOnly} back={() => navigate("home")} />
      {context.support_available === true &&
        <button type="button" className="r4-secondary" onClick={() => openSection("projectSupport")}>
          {ru ? "Поддержка проектов" : "Project support"}
        </button>}
    </>;
  if (registry && section === "projectSupport" && context.support_available === true)
    return <PlatformSupport subjectId={context.subject_id} locale={locale} back={() => navigate("home")} />;
  if (registry && section === "connections" && !bots && resources === null && !operations)
    return <section data-r4-level="connections" className="r4-section"><div className="s2-head">{back()}<R3Title title={ru ? "Боты и группы" : "Bots and groups"}
      help={ru ? "Откройте ресурс для проверки прав бота и диагностики." : "Open a resource to inspect bot permissions and diagnostics."} /></div>
      <div className="s2-links">
        <R3Row icon="bot" title={t("Боты")} onClick={() => showBots(true)} />
        <R3Row icon="team" title={t("Группы и каналы")} onClick={() => showResources("")} />
        {audit && <R3Row icon="log" title={t("Операции платформы")} onClick={() => showOperations(true)} />}
      </div>
    </section>;
  if (registry && section === "settings" && !plansOpen)
    return <PlatformSettings back={() => navigate("home")} related={(kind, project, id) => {
        if (kind === "ticket_history" && context.support_available === true)
          return <Related audit={audit} target={{ kind: "ticket", project, id }} />;
        return kind === "failed_operations" && audit
          ? <Related audit target={{ kind: "operation", project, id }} /> : null;
      }} subject={context.subject_id} owner={owner} locale={locale} plans={() => showPlans(true)} />;
  if (registry && plansOpen && !edit) {
    if (planPanel) return <PlatformSettings initialPanel={planPanel} subject={context.subject_id}
      owner={owner} locale={locale} back={() => setPlanPanel(undefined)} />;
    if (directory) return <Directory plansFirst audit={audit}
      support={context.support_available === true}
      back={() => { showDirectory(false); }} />;
    if (activePlan) return <section className="r4-section" data-r4-level="active-plan">
      <button data-r4-back className="r4-back r7-back" aria-label={t("Назад")} onClick={() => viewActivePlan(false)}><span aria-label={t("Назад")}>‹</span></button>
      <ActiveProjectPlans actor={context.subject_id} />
    </section>;
    return <section className="r4-section" data-r4-level="plans"><div className="s2-head">
      <button type="button" data-r4-back className="r4-back r7-back" aria-label={t("Назад")} onClick={() => showPlans(false)}>
        <span aria-label={t("Назад")}>‹</span>
      </button>
      <R3Title title={t("Тарифы и ограничения")} help={ru
        ? "Тарифы проекта доступны по его правам. Для клиента выберите владельца проекта."
        : "Project permissions govern plan access. Choose the project owner for customer usage."} /></div>
      <div className="r6-list">
        <R3Row icon="graph" title={ru ? "Каталог тарифов" : "Plan catalog"}
          detail={ru ? "Условия и лимиты тарифов" : "Plan terms and limits"} onClick={() => setPlanPanel("catalog")} />
        <R3Row icon="set" title={ru ? "Глобальные ограничения" : "Global limits"}
          detail={ru ? "Для всей платформы" : "Across all projects"} onClick={() => setPlanPanel("limits")} />
      </div>
      <div className="at-box stack-sm">
        <h2>{locale === "ru" ? "Проекты клиента" : "Customer projects"}</h2>
        <p>{locale === "ru"
          ? "Выберите клиента, чтобы увидеть тариф, расход и лимиты каждого его действующего проекта."
          : "Select a customer to see the plan, usage and limits for each active project they own."}</p>
        <button type="button" disabled={busy || older} onClick={() => showDirectory(true)}>
          {t("Найти клиента")}
        </button>
      </div>
      <ActiveProjectPlans actor={context.subject_id} enter={() => viewActivePlan(true)} />
      {/^subj-tg-[1-9][0-9]{0,19}$/.test(context.subject_id) && (
        <div className="at-box stack-sm">
          <h2>{locale === "ru" ? "Мои проекты" : "My projects"}</h2>
          <UserPlans key={context.subject_id} subject={context.subject_id} audit={audit} autoLoad />
        </div>
      )}
    </section>;
  }
  const directoryView = registry && directory && (
    <div key="directory" hidden={!!edit} className="s2-directory">
      {error && owner && <p role="alert">{t(error)} <button type="button" onClick={() => void load(false)}>{t("Повторить")}</button></p>}
      <Directory
        hiring={section === "staff"} period={userPeriod} days={days}
        manageAccess={owner ? context.subject_id : undefined}
        support={context.support_available === true}
        audit={audit}
        back={() => {
          showDirectory(false);
        }}
        changeRow={(u) => !busy && !error && owner && !u.global_owner && u.subject_id !== context.subject_id &&
          (u.admin_status === "active" || u.admin_status === "suspended") ? admins.find((a) => a.subject_id === u.subject_id &&
            a.status === u.admin_status && a.version === u.version) : undefined}
        change={(row, op, user) => start(op, row, undefined, personLabel(user))}
        canGrant={(u) => !busy && !error && owner && eligible(u)}
        grant={(u) => start("grant", undefined, u)}
      />
    </div>
  );
  if (directoryView && !edit) return <>{directoryView}</>;
  if (registry && resources !== null)
    return <ResourceRegistry initialKind={resources} audit={audit} back={() => { showResources(null); }} />;
  if (registry && audit && operations)
    return <Operations key={context.subject_id} back={() => { showOperations(false); }} />;
  if (registry && bots)
    return <BotRegistry audit={audit} back={() => { showBots(false); }} />;
  if (registry && browse)
    return (
      <Browse
        projectStatus={typeof browse === "string" ? browse : undefined}
        audit={audit}
        back={() => {
          showBrowse(false);
        }}
      />
    );
  return (
    <section data-r4-level={history ? "audit" : "staff"} className="r4-section">
      {directoryView}
      {!edit && (error || busy) && back()}
      {notice && <p role="status">{t(notice)}</p>}
      {notice && savedSubject && audit && <button disabled={busy || older}
        onClick={() => void load(true, undefined, {...allEvents, recipient: savedSubject})}>
        {ru ? "История изменения прав" : "Permission history"} · {readableSubject(savedSubject)}
      </button>}
      {error ? (
        <section className="at-box" role="alert">
          <p>{error && t(error)}</p>
          <button onClick={refresh}>{t("Обновить данные")}</button>
        </section>
      ) : busy ? (
        <p role="status">{t("Обновляем данные…")}</p>
      ) : history && audit ? (
        <AuditHistory
          back={back(section === "staff" ? "staff" : "home")}
          reviewer={context.rights.includes("audit.review") ? context.subject_id : undefined}
          reviewed={(seq, reviewer) => setEvents((rows) =>
            rows.map((row) => row.seq === seq ? { ...row, reviewer } : row))}
          events={events}
          registry={registry}
          admins={admins}
          more={more}
          busy={older}
          error={olderError}
          criteria={query}
          apply={(next) => void load(true, undefined, next)}
          loadMore={() => void load(true, events.at(-1)?.seq, query)}
        />
      ) : !registry ? null : edit && owner ? (
        <form
          data-r4-level={summary ? "staff-summary" : "staff-rights"} className="at-box at-admin r4-form r6-panel"
          onSubmit={(e) => {
            e.preventDefault();
            if (summary) void save(); else review(true);
          }}
        >
          <div className="s2-line"><h2>{t(actions[edit.op])}</h2>
            <small>{ru ? "Шаг" : "Step"} {summary ? 2 : 1} / 2</small>
          </div>
          <progress className="s6-progress" max={2} value={summary ? 2 : 1}
            aria-label={ru ? "Этап назначения" : "Access review step"} />
          <strong>{summary ? (ru ? "Проверка и подтверждение" : "Review and confirm")
            : permissions ? (ru ? "Выбор полномочий" : "Select permissions")
            : (ru ? "Последствия изменения" : "Review impact")}</strong>
          <small>{ru ? "Область доступа · Платформа" : "Scope · Platform"}</small>
          <p>{edit.candidate ? personLabel(edit.candidate) : edit.label || readableSubject(id)}</p>
          {!summary && permissions && (
            <fieldset>
              <legend>{t("Выберите хотя бы одно право")}</legend>
              {policyError ? <p role="alert">{t("Не удалось подтвердить текущие права. Обновите карточку.")}</p>
                : !allowed ? <p role="status">{t("Обновляем данные…")}</p>
                : !allowed.length && <p>{t("из перечисленных нет")}</p>}
              {edit.op === "grant" && browseRights.every(r => allowed?.includes(r)) &&
                <button type="button" className="at-link"
                  aria-pressed={rights.length === browseRights.length && browseRights.every(r => rights.includes(r))}
                  onClick={() => choose([...browseRights])}>
                  {locale === "ru" ? "Только просмотр реестра и истории" : "Read only — registry and history"}
                </button>}
              {Object.entries(labels).filter(([r]) => allowed?.includes(r) || rights.includes(r)).map(([r, label]) => (
                <div key={r}>
                  {r === "help.process" ? <h3>{ru ? "Поддержка GENEZIS" : "GENEZIS support"}</h3>
                    : r !== "audit.review" && <h3>{r === "registry.read" ? (ru ? "Реестры" : "Registries") : (ru ? "Журнал" : "Audit")}</h3>}
                  <label>
                    <input
                      type="checkbox"
                      aria-describedby={`hint-${r}`}
                      disabled={!allowed || (!rights.includes(r) && (!allowed.includes(r) ||
                        (r === "help.process" && !rights.includes("registry.read")) ||
                        (r === "audit.review" && !rights.includes("audit.read"))))}
                      checked={rights.includes(r)}
                      onChange={(e) =>
                        choose(
                          e.target.checked
                            ? [...rights, r]
                            : rights.filter((x) => x !== r),
                        )
                      }
                    />
                    {t(label)}
                  </label>
                  {r === "help.process" && !rights.includes("registry.read") &&
                    <small>{ru ? "Сначала включите «Просмотр реестра»." : "Enable View registry first."}</small>}
                </div>
              ))}
              <details><summary>{ru ? "Границы доступа" : "Access limits"}</summary>
                {Object.entries(labels).filter(([r]) => allowed?.includes(r) || rights.includes(r)).map(([r,label]) =>
                  <p key={r} id={`hint-${r}`}><strong>{t(label)}</strong> · {t(hints[r as keyof typeof hints])}</p>)}
                {rights.includes("registry.read") && <ul>
                  <li>{t("Проекты можно просматривать в реестре. Для управления нужны права в проекте.")}</li>
                  <li>{t("Для обработки обращений внутри проекта нужны отдельные права в этом проекте.")}</li>
                  <li>{t("Настройки платформы доступны только для просмотра.")}</li>
                </ul>}
              </details>
              <small>{locale === "ru"
                ? "Владелец платформы не изменится. Назначать сотрудников может только владелец."
                : "Platform ownership stays unchanged. Only the owner can appoint staff."}</small>
              {allowed && <div aria-live="polite">
                {rights.some(r => !allowed.includes(r)) &&
                  <p role="alert">{locale === "ru" ? "Снимите недоступные права" : "Remove unavailable permissions"} · {describe(rights.filter(r => !allowed.includes(r)))}</p>}
                {added.length > 0 && <p>{locale === "ru" ? "Получит" : "Will gain"} · {describe(added)}</p>}
                {removed.length > 0 && <p>{locale === "ru" ? "Потеряет" : "Will lose"} · {describe(removed)}</p>}
                {!added.length && !removed.length && edit.op === "change" &&
                  <p>{locale === "ru" ? "Права не изменились" : "Permissions unchanged"}</p>}
              </div>}
            </fieldset>
          )}
          {(summary || !permissions) && <p>
            {edit.op === "revoke"
              ? t("Доступ будет отозван. Для возврата потребуется новое назначение.")
              : edit.op === "suspend"
                ? t("Доступ будет закрыт до возобновления.")
                : edit.op === "resume"
                  ? t("Пользователь снова получит ранее назначенные права.")
                  : rights.includes("help.process")
                  ? t(hints["help.process"])
                  : rights.includes("audit.review")
                  ? t("Отметка не меняет права администратора.")
                  : t("Администратор сможет только просматривать выбранные разделы.")}
          </p>}
          {summary && <section className="s2-box">
            <h3>{ru ? "Сводка изменений" : "Review changes"}</h3>
            {permissions && <p>{ru ? "Новые полномочия" : "Resulting permissions"} · {describe(rights)}</p>}
            {permissions && added.length > 0 && <p>{ru ? "Получит" : "Will gain"} · {describe(added)}</p>}
            {permissions && removed.length > 0 && <p>{ru ? "Потеряет" : "Will lose"} · {describe(removed)}</p>}
            <button data-r4-back type="button" onClick={() => review(false)}>{ru ? "Изменить" : "Edit"}</button>
          </section>}
          <button className={edit.op === "revoke" || edit.op === "suspend" ? "r4-danger" : "r3-primary"}
            disabled={
              !id ||
              duplicate ||
              id === context.subject_id ||
              invalidSelection
            }
          >
            {summary ? (ru ? "Сохранить" : "Save") : (ru ? "К сводке" : "Review changes")}
          </button>
          <button
            type="button" data-r4-back={summary ? undefined : true}
            onClick={() => {
              store("");
              select(null);
              navigate(previous);
            }}
          >
            {t("Отмена")}
          </button>
        </form>
      ) : (
        <>
          <div className="s2-head">{back()}
            <R82RegistryTitle title="admins"
              disabled={busy || older} refresh={() => void load(false)}
              extra={owner ? <button type="button" className="r82-add"
                disabled={busy || older}
                aria-label={t("Назначить администратора")}
                onClick={() => { filterUsers(undefined); showDirectory(true); }}>
                <span aria-hidden="true">+</span>{ru ? "Добавить" : "Add"}
              </button> : undefined}
              help={ru
                ? "Для назначения выберите подтверждённого пользователя. Перед сохранением проверьте сводку прав."
                : "Choose a verified user to appoint. Review permissions before saving."} />
          </div>
          {!owner && <p>{locale === "ru"
            ? "Только владелец платформы может назначать администраторов, менять их права и отзывать доступ."
            : "Only the platform owner can appoint administrators, change their permissions or revoke access."}</p>}
          {!admins.length && <p>{t("В реестре пока нет назначений.")}</p>}
          {(admins.length > 1 || staffQuery || adminStatus) && (
            <section className="at-box stack-sm">
              <div className="s2-line">
                <input type="search" value={adminSearch} maxLength={128} autoComplete="off"
                  aria-label={ru ? "Поиск администратора по имени или ID" : "Find administrator by name or ID"}
                  placeholder={ru ? "Имя или ID" : "Name or ID"} onChange={e => searchAdmins(e.target.value)} />
                <R7Filter values={[adminStatus]} apply={v=>filterAdmins(v[0])}
                  fields={[[ru?"Статус администратора":"Administrator status",
                    Object.entries(states).map(([k,v])=>[k,t(v)])]]} />
              </div>
              <small role="status">{locale === "ru" ? "Найдено" : "Found"} · {visibleAdmins.length} / {admins.length}</small>
              {(adminSearch || adminStatus) && <button type="button" onClick={clearAdminFilters}>
                {locale === "ru" ? "Сбросить фильтры" : "Clear filters"}
              </button>}
            </section>
          )}
          {!!admins.length && !visibleAdmins.length && <p role="status">{ru ? "Нет совпадений. Измените фильтры." : "No matches. Adjust filters."}</p>}
          <div className="r6-list s6-list">{visibleAdmins.map((a) => (
            <details key={a.subject_id} className="s6-record">
              <summary><R3Icon name="shield" size={17} /><span><strong><bdi>{a.display_name || readableSubject(a.subject_id)}</bdi></strong>
                {a.display_name && <small>{readableSubject(a.subject_id)}</small>}
                <small>{ru ? "Полномочия" : "Permissions"} · {a.rights.length}</small></span>
                <span className="s2-badge" data-state={a.status}>{t(states[a.status])}</span>
              </summary>
              <div className="r6-stack">
              <Related audit={audit} target={{ kind: "user", id: a.subject_id, label: "Карточка пользователя" }} />

              <p>
                {a.rights
                  .map((r) => t(labels[r as keyof typeof labels]))
                  .join(", ")}
              </p>
              {owner && <StaffDates admin={a} audit={audit} />}
              {owner && audit && (
                <button onClick={() => void load(true, undefined, { ...allEvents, actor: a.subject_id })}>
                  {t("Действия сотрудника")}
                </button>
              )}
              {owner && a.subject_id !== context.subject_id && <>
                {a.status === "active" && <button onClick={() => start("change", a)}>{t(actions.change)}</button>}
                {a.status === "revoked" ? <button onClick={() => start("grant", a)}>{t(actions.grant)}</button> :
                  <details className="s2-risk"><summary>{ru ? "Управление доступом" : "Manage access"}</summary>
                    {a.status === "active" ?
                      <button className="r4-danger" onClick={() => start("suspend", a)}>{t(actions.suspend)}</button> :
                      <button onClick={() => start("resume", a)}>{t(actions.resume)}</button>}
                    <button className="r4-danger" onClick={() => start("revoke", a)}>{t(actions.revoke)}</button>
                  </details>}
              </>}
              </div>
            </details>
          ))}</div>
        </>
      )}
    </section>
  );
}

// The audit feed is newest first. Never substitute a change or resume for a grant.
async function assignmentDate(admin: Admin, cancelled: () => boolean) {
  let before: number | undefined;
  let version = admin.version;
  while (!cancelled()) {
    const rows: Event[] = await request("audit", {
      audit_target: admin.subject_id, ...(before && { before }),
    });
    if (!Array.isArray(rows) || rows.length > 100) return;
    for (const row of rows) {
      if (row.target !== admin.subject_id || !Number.isSafeInteger(row.seq) ||
          row.seq <= 0 || row.seq >= (before ?? Infinity) ||
          !validAdmin(row.result) || row.result.subject_id !== admin.subject_id ||
          row.result.version !== version || !Object.hasOwn(actions, row.operation)) return;
      if (row.operation === "grant") {
        if (row.result.status !== "active" || typeof row.occurred_at !== "string") return;
        return Math.floor(Date.parse(row.occurred_at) / 1000);
      }
      before = row.seq;
      version -= 1;
    }
    if (rows.length < 100 || version < 1) return;
  }
}

function StaffDates({ admin, audit }: { admin: Admin; audit: boolean }) {
  const { t } = usePlatformText();
  const [expanded, show] = useState(false);
  const [assigned, setAssigned] = useState<number | null>();
  const [activity, setActivity] = useState<number | null>();
  useEffect(() => {
    if (!expanded) return;
    let cancelled = false;
    setAssigned(undefined);
    setActivity(undefined);
    if (audit) {
      void assignmentDate(admin, () => cancelled).catch(() => null).then((date) => {
        if (!cancelled) setAssigned(date ?? null);
      });
    }
    void request<Page<VerifiedUser>>("users", { q: admin.subject_id, offset: 0, limit: 1 })
      .then(({ items }) => {
        const user = items[0];
        if (!validUser(user) || user.subject_id !== admin.subject_id ||
            user.version !== admin.version || user.admin_status !== admin.status ||
            !timestamp(user.last_activity_at) ||
            (timestamp(user.registered_at) && user.last_activity_at < user.registered_at)) return null;
        return user.last_activity_at;
      }).catch(() => null).then((date) => {
        if (!cancelled) setActivity(date);
      });
    return () => { cancelled = true; };
  }, [admin, audit, expanded]);
  function date(value: number | null | undefined) {
    return value === undefined ? t("Загружаем…") :
      timestamp(value) ? <DateLabel seconds={value} /> : t("нет данных");
  }
  return (
    <details onToggle={(event) => show(event.currentTarget.open)}>
      <summary>{t("Даты сотрудника")}</summary>
      {expanded && <>
        {audit && <p>{t("Дата назначения —")} {date(assigned)}</p>}
        <p>{t("Последняя активность в приложении —")} {date(activity)}</p>
      </>}
    </details>
  );
}

type TeamPage = {
  offset: number;
  next_offset: number | null;
  items: { subject_id: string; role: string }[];
};
type Item = {
  version?: number;
  team?: TeamPage;
  project_id: string;
  name?: string;
  status?: string;
  state?: string;
  resource_id?: string;
  resource_type?: string;
  facts?: {
    binding?: string;
    bot?: BotRow;
    entry?: { mode: string; state: string };
    observed_at?: number;
    expired?: boolean;
    rights?: Record<string, boolean>;
  } | null;
  command_id?: string;
  event_id?: string;
  created_at: number | null;
  activated_at?: number | null;
  owner_subject_id?: string | null;
};
type Page<T = Item> = {
  diagnostics_project?: string;
  items: T[];
  total: number;
  offset: number;
  limit: number;
  next_offset: number | null;
};
type BrowseMode = "projects" | "resources" | "timeline";
function timestamp(value: unknown): value is number {
  return (
    typeof value === "number" &&
    Number.isSafeInteger(value) &&
    value > 0 &&
    value <= 8640000000000
  );
}
function DateLabel({ seconds }: { seconds: number }) {
  const { locale } = usePlatformText();
  const date = new Date(seconds * 1000);
  return (
    <time dateTime={date.toISOString()}>{date.toLocaleString(locale === "en" ? "en-US" : "ru-RU")}</time>
  );
}
const resourceLabels: Record<string, TextKey> = {
  GROUP: "Группа", CHANNEL: "Канал",
  ACTIVE: "Активен", STAGED: "Подготовка", DISABLED: "Отключён",
  STRICT: "Строгий режим", FLEXIBLE: "Гибкий режим",
  PUBLISHED: "опубликована", DRAFT: "черновик", RETIRED: "снята с публикации",
};
const botFunctions: Record<string, TextKey> = {
  invite: "приглашение участников", restrict: "ограничение участников",
  delete: "удаление сообщений", post: "публикация сообщений",
};

type BotRow = {
  bot_id: string;
  binding_id: string;
  project_id: string;
  resource_id: string;
  version: number;
  status: "ACTIVE" | "STAGED" | "DISABLED" | "UNKNOWN";
  observation?: "OBSERVED_ONLY" | "CONFIRMED" | "UNVERIFIED" | "UNKNOWN";
  history?: { checked_at?: number | null; created_at: number | null; activated_at: number | null; updated_at: number | null };
};
const bindingStates = {
  ACTIVE: "Активен", STAGED: "Подготовка", DISABLED: "Отключён", UNKNOWN: "нет данных",
} as const;

const botObservations: Record<string, TextKey> = {
  OBSERVED_ONLY: "Только наблюдение", CONFIRMED: "Подтверждено",
  UNVERIFIED: "Не проверено", UNKNOWN: "нет данных",
};

function BindingBadge({ status }: { status?: string }) {
  const { t, locale } = usePlatformText();
  const [tick, reveal] = useState(0);
  useEffect(() => {
    if (!tick) return;
    const timer = window.setTimeout(() => reveal(0), 5000);
    return () => window.clearTimeout(timer);
  }, [tick, status]);
  const key = status && Object.hasOwn(bindingStates,status) ? status as keyof typeof bindingStates : "UNKNOWN";
  const text = t(bindingStates[key]);
  const hint = key === "ACTIVE"
    ? (locale === "ru" ? "Привязка бота активна" : "Bot binding is active")
    : t("Статус привязки бота —") + " " + text;
  return <>
    <button type="button" className="s2-badge" data-state={key} aria-label={hint}
      aria-expanded={!!tick} onClick={() => reveal(n => n+1)}>{text}</button>
    {!!tick && <small className="s2-binding-hint" role="status">{hint}. {t("Статус в системе не подтверждает доступность бота.")}</small>}
  </>;
}

function Filters({ count, expanded, toggle }: { count: number; expanded: boolean; toggle: () => void }) {
  const { locale } = usePlatformText();
  return <button type="button" aria-expanded={expanded} onClick={toggle}>
    {locale === "ru" ? "Фильтры" : "Filters"} · {count}
  </button>;
}

function R82RegistryTitle({ title, help, refresh, disabled, extra }: {
  title: string;
  help: string;
  refresh: () => void;
  disabled: boolean;
  extra?: R82Node;
}) {
  const { t, locale } = usePlatformText();
  const [helpOpen, showHelp] = useState(false);
  return <div className="r82-title">
    <h1>{title}</h1>
    {extra}
    <button type="button" className="r7-icon-action r82-refresh"
      aria-label={t("Обновить")} disabled={disabled}
      onClick={refresh}>↻</button>
    <button type="button" className="r3-question r82-help"
      aria-label={locale === "ru" ? "Справка" : "Help"}
      aria-haspopup="dialog" onClick={() => showHelp(true)}>?</button>
    <SafeDialog open={helpOpen} title={title} onClose={() => showHelp(false)}>
      <p>{help}</p>
    </SafeDialog>
  </div>;
}

function BotRegistry({ audit, back, linked }: { nested?: boolean; audit: boolean; back: () => void; linked?: BotRow }) {
  const { t, locale } = usePlatformText();
  const [bindingFilter, filterBinding] = useState("");
  const [search, typeId] = useState("");
  const [query, setQuery] = useState<{ offset: number; selected?: BotRow; botId?: string }>({ offset: 0, selected: linked });
  const [page, setPage] = useState<Page<BotRow>>();
  const [error, fail] = useState<TextKey | "">("");
  const { selected, offset, botId } = query;
  const visible = page?.items.filter(b => selected || !bindingFilter || b.status === bindingFilter);
  const rememberBot = useR7Return(!!selected, !!page);
  function open(next: typeof query) {
    setPage(undefined);
    fail("");
    setQuery(next);
  }
  function filter(id: string) {
    filterBinding("");
    typeId(id);
    open({ offset: 0, botId: id || undefined });
  }
  useEffect(() => {
    let current = true;
    request<Page<BotRow>>("bots", selected ? { binding_id: selected.binding_id } : { offset, ...(botId && { bot_id: botId }) })
      .then((data) => {
        const start = selected ? 0 : offset;
        if (!Array.isArray(data.items) || data.offset !== start ||
            !Number.isSafeInteger(data.total) || data.total < 0 ||
            data.items.length !== Math.min(25, Math.max(0, data.total - start)) ||
            data.next_offset !== (start + 25 < data.total ? start + 25 : null) ||
            (selected && data.total !== 1) ||
            new Set(data.items.map((b) => b.binding_id)).size !== data.items.length ||
            (botId && !data.items.every((b) => b.bot_id === botId)) ||
            !data.items.every((b) => typeof b.bot_id === "string" && /^[0-9]{1,20}$/.test(b.bot_id) &&
              [b.binding_id, b.project_id, b.resource_id].every((id) =>
                typeof id === "string" && id.length > 0 && id.length <= 128 && !id.includes(":")) &&
              typeof b.status === "string" && Object.hasOwn(bindingStates, b.status) &&
              Number.isSafeInteger(b.version) && b.version > 0 &&
              (!selected || (b.binding_id === selected.binding_id && b.bot_id === selected.bot_id &&
                b.project_id === selected.project_id && b.resource_id === selected.resource_id &&
                b.version >= selected.version)))) throw Error();
        if (current) setPage(data);
      }).catch((e) => { if (current) fail(message(e)); });
    return () => { current = false; };
  }, [query]);
  return (
    <section className="r4-section" data-r4-level={selected ? "bot" : "bots"}><div className="s2-head">
      <button data-r4-back className="r4-back r7-back" aria-label={t("Назад")} onClick={() => selected && !linked ? open({ offset, botId }) : back()}>
        <span aria-label={t("Назад")}>‹</span>
      </button>
      {selected
        ? <R3Title title={t("Карточка бота")}
            help={t("Статус в системе не подтверждает доступность бота.")} />
        : <R82RegistryTitle title={t("Боты")}
            disabled={!page && !error} refresh={() => open({ ...query })}
            help={locale === "ru"
              ? "Здесь показаны доступные вам подключения ботов к проектам. Статус в системе не подтверждает доступность бота. Действующая привязка не гарантирует, что бот отвечает."
              : "These are the bot connections to projects you can access. A system status does not confirm bot availability. An active binding does not guarantee that the bot responds."} />}
      </div>
      {!selected && <form className="at-box" onSubmit={(event) => {
        event.preventDefault();
        if (/^[0-9]{1,20}$/.test(search)) open({ offset: 0, botId: search });
      }}>
        <div className="s2-search">
          <input type="search" aria-label={t("Поиск по точному ID бота")} placeholder={locale === "ru" ? "Точный ID бота" : "Exact bot ID"} inputMode="numeric"
            pattern="[0-9]{1,20}" required value={search} onChange={event => typeId(event.target.value)} />
          <button className="r4-primary" disabled={!/^[0-9]{1,20}$/.test(search)}>{t("Найти")}</button>
          <small className="r71-scope">{locale==="ru"?"ID по всему реестру":"ID across registry"}</small>
          <R7Filter values={[bindingFilter]} apply={v=>filterBinding(v[0])}
            fields={[[locale==="ru"?"Привязка на этой странице":"Binding on this page",
              Object.entries(bindingStates).map(([k,v])=>[k,t(v)])]]} />
        </div>
        {botId && <button type="button" onClick={() => filter("")}>{t("Сбросить поиск")}</button>}
      </form>}
      {error ? <p role="alert">{t(error)}</p> : !page && <p role="status">{t("Загружаем…")}</p>}
      {page?.total===0 && <p>{botId || bindingFilter
        ? (locale==="ru"?"По заданным условиям боты не найдены.":"No matching bots.")
        : t("Нет доступных привязок.")}</p>}
      {!selected && page && page.total > 0 && !visible?.length &&
        <p>{locale === "ru" ? "На этой странице нет совпадений." : "No matches on this page."}</p>}
      <div className="r6-list s6-list">{visible?.map((b) => (
        <article className="at-box" key={b.binding_id}>
          <div className="s2-binding">
            {selected ? <strong>{t("Бот")} · {b.bot_id}</strong> :
              <button className="s6-inline" onClick={() => { rememberBot(); open({ offset, botId, selected: b }); }}>
                <R3Icon name="bot" /><span>{t("Бот")} · {b.bot_id}<small>{t("Открыть карточку бота")}</small></span>
                <R3Icon name="go" size={16} />
              </button>}
            <BindingBadge status={b.status} />
          </div>
          {selected && <>
          <RecordDetails lines={[`${t("Код проекта —")} ${b.project_id}`, `${t("Код привязки —")} ${b.binding_id}`,
            `${t("Версия записи —")} ${b.version}`]} />
            <p>{t("Сохранённый результат проверки —")} {t(
              b.status !== "UNKNOWN" && b.observation && Object.hasOwn(botObservations, b.observation)
                ? botObservations[b.observation] : "нет данных",
            )}</p>
            {!linked && <button onClick={() => filter(b.bot_id)}>{t("Все доступные привязки этого бота")}</button>}
            <RecordDetails lines={[`${t("Ресурс —")} ${b.resource_id}`]} />
            <Related audit={audit} target={{ kind: "project", id: b.project_id }} />
            <Related audit={audit} target={{ kind: "project", id: b.project_id, timeline: true }} />
            <Related audit={audit} target={{ kind: "resource", id: b.resource_id, project: b.project_id }} />

            <small>{t("Статус в системе не подтверждает доступность бота.")}</small>
            {audit && b.history && <details>
              <summary>{t("История привязки")}</summary>
              {([
                ["Привязка создана —", b.history.created_at],
                ["Активация —", b.history.activated_at],
                ["Последняя проверка —", b.history.checked_at],
                ["Последнее обновление —", b.history.updated_at],
              ] as const).map(([label, time]) => (
                <p key={label}>{t(label)} {timestamp(time) ? <DateLabel seconds={time} /> : t("нет данных")}</p>
              ))}
            </details>}
          </>}
        </article>
      ))}</div>
      {!selected && offset > 0 && <button onClick={() => open({ botId, offset: offset - 25 })}>{t("Предыдущая страница")}</button>}
      {!selected && page?.next_offset != null &&
        <button onClick={() => open({ botId, offset: page.next_offset! })}>{t("Следующая страница")}</button>}
      {selected && <button type="button" className="r7-icon-action"
        aria-label={t("Обновить")} disabled={!page && !error}
        onClick={() => open({ ...query })}>↻</button>}
    </section>
  );
}

function ResourceFacts({ item, audit }: { item: Item; audit: boolean }) {
  const { t, locale } = usePlatformText();
  const facts = item.facts;
  const entry = facts?.entry;
  const link = facts?.bot;
  const unknown = t("нет данных");
  const label = (key?: string) =>
    typeof key === "string" && Object.hasOwn(resourceLabels, key)
      ? t(resourceLabels[key]) : unknown;
  const keys = Object.keys(botFunctions);
  if (typeof facts?.rights?.admin === "boolean") keys.unshift("admin");
  const checked = facts?.binding === "ACTIVE" && timestamp(facts.observed_at);
  const permissions = checked && !facts?.expired && facts?.rights &&
    keys.every((key) => typeof facts.rights?.[key] === "boolean")
    ? keys.filter((key) => facts.rights?.[key]).map((key) => t(key === "admin" ? "права администратора" : botFunctions[key]))
    : null;
  return (
    <>
      <p>{t("Ресурс —")} {label(item.resource_type)}</p>
      {item.resource_id && <RecordDetails lines={[`${t("Ресурс —")} ${item.resource_id}`]} />}
      {facts?.binding==="ACTIVE" && <p className="r7-ok">
        {locale==="ru"?"Подключение активно":"Connection active"}</p>}
      {checked && facts?.expired && <p className="r7-warn">{locale==="ru"
        ?"Нужна повторная проверка прав. Владелец проекта может запустить её в разделе «Боты и группы»."
        :"Permissions need rechecking. The project owner can start a check in Bots and groups."}</p>}

      {link && link.project_id === item.project_id && link.resource_id === item.resource_id &&
        link.status === facts?.binding && (link.status === "ACTIVE" || link.status === "STAGED") &&
        typeof link.binding_id === "string" && link.binding_id &&
        <Related audit={audit} target={{ kind: "bot", bot: link }} />}
      {item.resource_id && <details><summary>{locale==="ru"?"Диагностика подключения":"Connection diagnostics"}</summary>
        <p>{locale==="ru"?"Для работы с диагностическими случаями нужны отдельный сеанс оператора с FIDO2 и полномочия в проекте. Просмотр реестра их не предоставляет."
        :"Diagnostic cases require a separate operator session with FIDO2 and project permissions. Registry access does not grant these permissions."}</p>
        <PlatformOp key={JSON.stringify([item.project_id,item.resource_id])} project={item.project_id} resource={item.resource_id}/>
      </details>}
      <p>{t("Политика входа —")} {entry
        ? <>{label(entry.mode)} · {label(entry.state)}</> : unknown}</p>
      {checked && <p>{t("Проверка прав —")} <DateLabel seconds={facts.observed_at!} /></p>}
      <p>{t("Права при проверке —")} {checked && facts?.expired
        ? t("Срок проверки истёк")
        : permissions ? permissions.join(", ") || t("из перечисленных нет") : unknown}</p>
    </>
  );
}

function ProjectTeam({ project, audit }: { project: Item; audit: boolean }) {
  const { t } = usePlatformText();
  const [offset, go] = useState<number | null>(0);
  const [page, setPage] = useState<TeamPage>();
  const [error, fail] = useState<TextKey | "">("");
  const roles: Record<string, TextKey> = {
    OWNER: "Владелец", ADMIN: "Администратор", MODERATOR: "Модератор", MEMBER: "Участник",
  };
  function open(next: number | null) {
    setPage(undefined);
    fail("");
    go(next);
  }
  useEffect(() => {
    if (offset === null) return;
    let current = true;
    request<Page>("projects", {
      project_id: project.project_id, offset: 0, limit: 1, team_offset: offset,
      ...(project.owner_subject_id ? { owner_subject_id: project.owner_subject_id } : {}),
    }).then((result) => {
      const row = result.items[0];
      const team = row?.team;
      if (result.items.length !== 1 || row.project_id !== project.project_id ||
          !project.owner_subject_id || row.owner_subject_id !== project.owner_subject_id ||
          !team || team.offset !== offset || !Array.isArray(team.items) || team.items.length > 25 ||
          (team.next_offset !== null && (team.next_offset !== offset + 25 || team.items.length !== 25)) ||
          !team.items.every((m) => typeof m.subject_id === "string" && m.subject_id.trim() &&
            typeof m.role === "string" && Object.hasOwn(roles, m.role))) {
        if (current) fail("нет данных");
        return;
      }
      if (current) setPage(team);
    }).catch((e) => { if (current) fail(message(e)); });
    return () => { current = false; };
  }, [offset, project]);
  return (
    <div>
      {error && <p role="alert">{t(error)}</p>}
      {offset !== null && !page && !error && <p role="status">{t("Загружаем…")}</p>}
      {page && <>
        {!page.items.length && <p>{t("Действующих участников нет.")}</p>}
        <div className="r6-list s6-list r82-team">{page.items.map((m) => <article key={m.subject_id}>
          <span className="r82-member">
            <bdi>{readableSubject(m.subject_id)}</bdi>
            <small>{t(roles[m.role])}</small>
          </span>
          <Related audit={audit} target={{ kind: "user", id: m.subject_id, label: "Карточка пользователя" }} />
        </article>)}</div>
        {page.offset > 0 && <button onClick={() => open(page.offset - 25)}>{t("Предыдущая страница")}</button>}
        {page.next_offset !== null && <button onClick={() => open(page.next_offset)}>{t("Следующая страница")}</button>}
      </>}
    </div>
  );
}

function ProjectDiagnostics({ projectId, events }: { projectId: string; events: Item[] }) {
  const { t, locale } = usePlatformText();
  const [data, setData] = useState<DiagnosticsReadResult>();
  const [busy, wait] = useState(false);
  const [error, fail] = useState(false);
  const [selection, select] = useState("");
  async function read() {
    if (busy) return;
    wait(true);
    fail(false);
    setData(undefined);
    try {
      const { result } = await readDiagnostics(projectId, selection || undefined);
      const op = result.operation;
      if (result.status !== "DIAGNOSTICS_READY" || result.scope.kind !== "TENANT" ||
          result.scope.tenant_id !== projectId || result.scope.resource_id != null ||
          !Array.isArray(result.diagnostic_entries) ||
          !result.diagnostic_entries.every((entry) => typeof entry.safe_summary === "string" &&
            typeof entry.recorded_at === "string" && Number.isFinite(Date.parse(entry.recorded_at))) ||
          (selection ? !op || op.operation_id !== selection ||
            !events.some((row) => row.event_id === selection && row.command_id === op.command_id) ||
            typeof op.local_state !== "string" || typeof op.external_state !== "string" : op != null))
        throw Error();
      setData(result);
    } catch {
      fail(true);
    } finally {
      wait(false);
    }
  }
  return (
    <section className="at-box">
      {events.length > 0 && (
        <label>{t("Диагностика операции")}
          <select disabled={busy} value={selection} style={{ maxWidth: "100%" }}
            onChange={(e) => { select(e.target.value); setData(undefined); fail(false); }}>
            <option value="">{t("Диагностика проекта")}</option>
            {events.map((row) => <option key={row.event_id} value={row.event_id}>
              {row.command_id} · {row.event_id}
            </option>)}
          </select>
        </label>
      )}
      <button disabled={busy} onClick={read}>
        {busy ? t("Загружаем…") : selection ? t("Диагностика операции") : t("Диагностика проекта")}
      </button>
      {error && <p role="alert">{t("Диагностика недоступна.")}</p>}
      {data && <>
        {data.operation ? <>
          <p>{t("Локальное состояние —")} {data.operation.local_state}</p>
          <p>{t("Внешнее состояние —")} {data.operation.external_state}</p>
        </> : data.diagnostic_entries.length === 0 ? <p>{t("Нет диагностических записей.")}</p>
          : data.diagnostic_entries.map((entry) => (
            <p key={entry.entry_id}>
              <time dateTime={entry.recorded_at}>{new Date(entry.recorded_at).toLocaleString(locale)}</time>
              {" · "}{entry.safe_summary}
            </p>
          ))}
        <button onClick={() => setData(undefined)}>{t("Закрыть диагностику")}</button>
      </>}
    </section>
  );
}

type RegistryResource = Item & { project_name: string; resource_id: string; name: string };

type OperationRow = {
  control?: { action: "cancel" | "reconcile"; version: number };
  event_id: string;
  project_id: string;
  resource_id: string | null;
  command_id: string;
  state: string;
  created_at: number;
};

function validOperation(row: OperationRow) {
  return [row.event_id, row.project_id, row.command_id, row.state].every(
    (v) => typeof v === "string" && v.trim() !== "",
  ) && (row.resource_id === null || typeof row.resource_id === "string") && timestamp(row.created_at);
}

function personLabel(user: VerifiedUser) {
  const name = typeof user.display_name === "string" && user.display_name.trim();
  const tag = typeof user.telegram_username === "string" && user.telegram_username ? "@" + user.telegram_username.replace(/^@/, "") : "";
  return Array.from(new Set([name, tag, readableSubject(user.subject_id)].filter(Boolean))).join(" · ");
}

function readableSubject(value: string) {
  return /^subj-tg-[1-9][0-9]{0,19}$/.test(value) ? "Telegram ID · " + value.slice(8) : value;
}

const r7Names:Record<string,[string,string]>={
  "ft.projects.archive":["Архивирование проекта","Archive project"],
  "ft.projects.restore":["Восстановление проекта","Restore project"],
  "ft.projects.activate":["Активация проекта","Project activation"],
  "ft.projects.delete_draft":["Удаление черновика","Delete draft"],
  "ft.projects.create":["Создание проекта","Project creation"],
  "ft.projects.edit":["Изменение проекта","Project update"],
  "ft.projects.switch":["Выбор проекта","Project selection"],
  "ft.projects.save":["Сохранение настройки проекта","Save project setup"],
  "capability.invite":["Приглашение в команду","Team invitation"],
    "entry.action": ["Управление вступлением","Entry action"],
    "binding.stage": ["Подготовка подключения","Prepare connection"],
    "binding.activate": ["Активация подключения","Activate connection"],
    "settings.update": ["Изменение настроек","Update settings"],
    "rule.publish": ["Публикация правила","Publish rule"],
    "form.publish": ["Публикация анкеты","Publish form"],
    "operation.cancel": ["Отмена операции","Cancel operation"],
    "operation.reconcile": ["Сверка результата","Reconcile result"],
    "plan.change": ["Смена тарифа","Change plan"],
    "ticket.reply": ["Ответ по обращению","Ticket reply"],
    "ticket.assign": ["Назначение исполнителя","Assign ticket"],
    "member.restrict": ["Ограничение участника","Restrict member"],
    "resource.connect": ["Подключение ресурса","Connect resource"],
};
const r82Commands:Record<string,[string,string]>={
  "cr-12.capability.accept.v1":["Принятие приглашения","Accept invitation"],
  "cr-12.capability.revoke.v1":["Отзыв доступа или приглашения","Revoke access or invitation"],
  "cr-01.project.create.v1":["Создание проекта","Create project"],
  "cr-01.resource.register.v1":["Регистрация ресурса","Register resource"],
  "cr-01.resource.control.verify.v1":["Проверка прав на ресурс","Verify resource control"],
  "cr-01.resource.update.v1":["Изменение ресурса","Update resource"],
  "cr-01.binding.rotate.v1":["Ротация привязки","Rotate binding"],
  "cr-01.binding.transfer.v1":["Перенос привязки","Transfer binding"],
  "cr-01.binding.disconnect.v1":["Отключение привязки","Disconnect binding"],
  "cr-08.restriction.apply.v1":["Установка ограничения","Apply restriction"],
  "cr-08.restriction.lift.v1":["Снятие ограничения","Lift restriction"],
};
function actionText(code:string,ru:boolean) {
  const exact=code.toLowerCase();
  if(Object.hasOwn(r82Commands,exact))return r82Commands[exact][ru?0:1];
  const k=code.replace(/^CR-\d+\./i,"").replace(/\.v\d+$/i,"").toLowerCase();
  return Object.hasOwn(r7Names,k)?r7Names[k][ru?0:1]:code;
}
function actionSearch(value:string) {
  const q=value.trim().toLowerCase();
  if(!q)return "";
  const entries=Object.entries({...r7Names,...r82Commands});
  const exact=entries.filter(([,names])=>names.some(s=>s.toLowerCase()===q));
  const hits=exact.length?exact:entries.filter(([,names])=>
    names.some(s=>s.toLowerCase().includes(q)));
  return hits.length===1?hits[0][0]:value.trim();
}
function CommandName({command}:{command:string}) {
  return <>{actionText(command,usePlatformText().locale==="ru")}</>;
}
function R7Event({row}:{row:Item|OperationRow}) {
  const {locale,t}=usePlatformText();
  const state=("status" in row?row.status:undefined)??row.state??"UNKNOWN";
  const captions:Record<string,TextKey>={
    QUEUED:"В очереди",RUNNING:"Выполняется",CANCELLED:"Отменена",
    UNKNOWN:"Результат неизвестен",CONFIRMED:"Подтверждено",
    SUCCEEDED:"Выполнено",COMPLETED:"Завершено",FAILED:"Ошибка",PENDING:"В ожидании"
  };
  const name="name" in row && typeof row.name==="string"
    ? row.name.trim() : "";
  const resource=row.resource_id?.trim();
  const kind=resource
    ? (locale==="ru"?"Ресурс":"Resource")
    : (locale==="ru"?"Проект":"Project");
  return <span className="r7-event">
    <span><strong>{actionText(row.command_id??"",locale==="ru")}</strong>
      <small className="r71-object">{kind} · <bdi>{name||resource||row.project_id}</bdi></small></span>
    <small data-result={state}>{Object.hasOwn(captions,state)?t(captions[state]):state}</small>
  </span>
}

function RecordDetails({ lines, compact=false }: {lines: string[]; compact?: boolean}) {
  const { locale } = usePlatformText();
  const [result, report] = useState("");
  const ru = locale === "ru";
  const value = lines.filter(Boolean).join("\n");
  async function copy() {
    try {
      await navigator.clipboard.writeText(value);
      report(ru ? "Скопировано" : "Copied");
    } catch {
      report(ru ? "Выделите текст для копирования" : "Select the text to copy it");
    }
  }
  return <details className={compact?"s2-record r82-details":"s2-record"} onToggle={() => report("")}>
    <summary>{compact ? <>
      <span className="r82-expand">{ru?"Подробности":"Details"}</span>
      <span className="r82-collapse">{ru?"Свернуть":"Collapse"}</span>
      <svg className="r82-chevron" aria-hidden="true" width="14" height="14" viewBox="0 0 16 16"><path d="M3 6l5 5 5-5" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round"/></svg>
    </> : (ru ? "Подробности" : "Details")}</summary>
    <p style={{whiteSpace:"pre-wrap",userSelect:"text"}}>{value}</p>
    <button type="button" onClick={copy}>{ru ? "Скопировать" : "Copy"}</button>
    <small role="status">{result}</small>
  </details>;
}

function OperationStatus({ row }: { row: OperationRow }) {
  const { t } = usePlatformText();
  const status: Record<string, TextKey> = {
    QUEUED: "В очереди", RUNNING: "Выполняется", CANCELLED: "Отменена",
    UNKNOWN: "Результат неизвестен", CONFIRMED: "Подтверждено",
    SUCCEEDED: "Выполнено", COMPLETED: "Завершено", FAILED: "Ошибка", PENDING: "В ожидании",
  };
  return <span className="r82-result" data-state={row.state}>
      {Object.hasOwn(status,row.state)?t(status[row.state]):row.state}
    </span>;
}

function OperationSummary({ row }: { row: OperationRow }) {
  const { t } = usePlatformText();
  return <div className="r82-operation">
    <strong><CommandName command={row.command_id} /></strong>
    <p>{row.resource_id ? t("Ресурс —") + " " + row.resource_id : t("Проект —") + " " + row.project_id}</p>
    <DateLabel seconds={row.created_at} />
    <R7Copy code={row.command_id}/>
    <RecordDetails compact lines={[`${t("Код операции —")} ${row.event_id}`,
      `${t("Код проекта —")} ${row.project_id}`,row.command_id,row.state]}/>
  </div>;
}

async function readOperation(id: string, project: string) {
  const data = await request<Page<OperationRow>>("operations", { operation_id: id, project_id: project });
  const row = data.items[0];
  if (data.total !== 1 || data.items.length !== 1 || !validOperation(row) ||
      row.event_id !== id || row.project_id !== project) throw Error();
  return row;
}

function OperationCard({ initial, back, changed }: {
  initial: OperationRow;
  back: () => void;
  changed?: (row: OperationRow) => void;
}) {
  const { t } = usePlatformText();
  const [row, set] = useState(initial);
  const [confirm, ask] = useState(false);
  const [busy, wait] = useState(false);
  const [error, fail] = useState<TextKey>();
  const [notice, notify] = useState<TextKey>();
  const pending = useRef(false);
  const control = row.control;
  const cancel = control?.action === "cancel" && row.state === "QUEUED";
  const reconcile = control?.action === "reconcile" && ["UNKNOWN", "RUNNING"].includes(row.state);
  const allowed = control && Number.isSafeInteger(control.version) && control.version > 0 &&
    row.resource_id && (cancel || reconcile);

  async function run(mutate: boolean) {
    if (pending.current || (mutate && (!confirm || error || !allowed))) return;
    pending.current = true;
    wait(true);
    ask(false);
    notify(undefined);
    try {
      let outcome: string | undefined;
      if (mutate && control && row.resource_id) {
        const params = { tenantId: row.project_id, resourceId: row.resource_id,
          operationId: row.event_id, expectedVersion: control.version };
        // Never supply an observation or replay the original command.
        const { result } = await (cancel ? cancelOperation(params) : reconcileOperation(params));
        if (result.operation_id !== row.event_id ||
            (result.version != null && result.version !== control.version + 1) ||
            !(cancel ? ["CANCELLED", "UNKNOWN"] : ["CONFIRMED", "FAILED", "UNKNOWN"]).includes(result.state))
          throw Error();
        outcome = result.state;
      }
      const fresh = await readOperation(row.event_id, row.project_id);
      if (fresh.resource_id !== row.resource_id || fresh.command_id !== row.command_id ||
          (mutate && fresh.control && control && fresh.control.version <= control.version)) throw Error();
      set(fresh);
      changed?.(fresh);
      fail(undefined);
      if (outcome && fresh.state === "UNKNOWN") notify("Результат остаётся неизвестным. Повторной отправки не было.");
      else if (outcome && fresh.state === outcome && ["CONFIRMED","CANCELLED"].includes(outcome)) notify("Запрос выполнен.");
    } catch (err) {
      fail(message(err));
    } finally {
      pending.current = false;
      wait(false);
    }
  }
  return <section className="r4-section" data-r4-level="operation">
    <div className="s2-head"><button data-r4-back className="r4-back r7-back" aria-label={t("Назад")} disabled={busy} onClick={back}><span aria-label={t("Назад")}>‹</span></button>
      <h2>{t("Карточка операции")}</h2>
      {!error && <OperationStatus row={row} />}</div>
    {error ? <p role="alert">{t(error)}</p> : <>
      <OperationSummary row={row} />
      {notice && <p role="status">{t(notice)}</p>}
      {allowed && !busy && (confirm ? <>
        <p>{t(cancel ? "Отмена возможна только до отправки. Подтвердить отмену?"
          : "Сверить по сохранённым наблюдениям без повторной отправки?")}</p>
        <button className={cancel ? "r4-danger" : "r4-primary"} onClick={() => void run(true)}>{t("Подтвердить")}</button>
        <button onClick={() => ask(false)}>{t("Отмена")}</button>
      </> : <button className={cancel ? "r4-danger" : "r4-primary"} onClick={() => ask(true)}>{t(cancel ? "Отменить операцию" : "Сверить результат")}</button>)}
      <Related audit target={{ kind: "project", id: row.project_id }} />
      {row.resource_id && <Related audit target={{ kind: "resource", id: row.resource_id, project: row.project_id }} />}
    </>}
    {busy && <p role="status">{t("Загружаем…")}</p>}
    {(error || control) && <button disabled={busy} onClick={() => void run(false)}>{t("Обновить")}</button>}
  </section>;
}

function Operations({ back }: { back: () => void }) {
  const { t, locale } = usePlatformText();
  const [search, edit] = useState("");
  const [query, setQuery] = useState({ q: "", offset: 0 });
  const [page, set] = useState<Page<OperationRow>>();
  const [error, fail] = useState<TextKey>();
  function load(q: string, offset = 0) {
    edit(q);
    set(undefined);
    fail(undefined);
    setQuery({ q, offset });
  }
  useEffect(() => {
    let current = true;
    const { q, offset } = query;
    request<Page<OperationRow>>("operations", { offset, ...(q && { q:actionSearch(q) }) }).then((data) => {
      if (!Array.isArray(data.items) || data.offset !== offset || data.limit !== 25 ||
          !Number.isSafeInteger(data.total) || data.total < 0 ||
          data.items.length !== Math.min(25, Math.max(0, data.total - offset)) ||
          data.next_offset !== (offset + 25 < data.total ? offset + 25 : null) ||
          !data.items.every(validOperation) ||
          new Set(data.items.map((row) => row.event_id)).size !== data.items.length) throw Error();
      if (current) set(data);
    }).catch((err) => { if (current) fail(message(err)); });
    return () => { current = false; };
  }, [query]);
  return <section className="r4-section" data-r4-level="operations"><div className="s2-head">
    <button data-r4-back className="r4-back r7-back" aria-label={t("Назад")} onClick={back}><span aria-label={t("Назад")}>‹</span></button>
    <R82RegistryTitle title={t("Операции платформы")}
      help={t("Открыть операцию")} disabled={!page && !error}
      refresh={() => load(query.q)} /></div>
    <form className="at-box" onSubmit={(event) => { event.preventDefault(); load(search.trim()); }}>
      <div className="s2-line">
        <input type="search" aria-label={t("Поиск по коду операции, проекту, ресурсу, команде или статусу")}
          placeholder={locale==="ru"?"Действие или код":"Action or code"} maxLength={128} value={search}
          onChange={(event) => edit(event.target.value)} />
        <button className="r4-primary">{t("Найти")}</button>
      </div>
      {query.q && <button type="button" onClick={() => load("")}>{t("Сбросить поиск")}</button>}
    </form>
    {error ? <p role="alert">{t(error)}</p> : !page && <p role="status">{t("Загружаем…")}</p>}
    {page && <p role="status">{page.items.length ? t("Найдено записей — ") + page.total : t("Записей нет")}</p>}
    <div className="r6-list s6-list">{page?.items.map((row) => (
      <article className="at-box" key={row.event_id} style={{ overflowWrap: "anywhere" }}>
        <Related audit trigger={<R7Event row={row}/>} target={{ kind: "operation", id: row.event_id, project: row.project_id,
          changed: (fresh) => set((old) => old && ({ ...old, items: old.items.map((item) =>
            item.event_id === fresh.event_id && item.project_id === fresh.project_id ? fresh : item) })),
        }} />
      </article>
    ))}</div>
    {page && page.offset > 0 && <button onClick={() => load(query.q, page.offset - 25)}>{t("Предыдущая страница")}</button>}
    {page?.next_offset != null && <button onClick={() => load(query.q, page.next_offset!)}>{t("Следующая страница")}</button>}
  </section>;
}

type Destination =
  | { kind: "ticket"; project: string; id: string }
  | { kind: "operation"; id: string; project: string; changed?: (row: OperationRow) => void }
  | { kind: "project"; id: string; timeline?: boolean }
  | { kind: "resource"; project: string; id: string; group?: boolean }
  | { kind: "bot"; bot: BotRow }
  | { kind: "user"; id: string; label: TextKey }
  | { kind: "event"; event: Event };

// Keep the source mounted. Only identifiers cross into a new authorization check.
export function Related({ target, audit, trigger }: { target: Destination; audit: boolean; trigger?: React.ReactNode }) {
  const { t, locale } = usePlatformText();
  const dialog = useRef<HTMLDialogElement>(null);
  const [opened, show] = useState<Destination>();
  if (target.kind === "user" && !/^subj-tg-[1-9][0-9]{0,19}$/.test(target.id)) return null;
  if (!audit && (target.kind === "event" || target.kind === "operation" || (target.kind === "project" && target.timeline))) return null;
  const label = target.kind === "ticket" ? (locale === "ru" ? "Открыть обращение" : "Open ticket") : t(target.kind === "operation" ? "Открыть операцию" : target.kind === "user" ? target.label : target.kind === "bot" ? "Открыть карточку бота"
    : target.kind === "resource" ? (target.group ? "Открыть группу" : "Открыть ресурс")
    : target.kind === "project" ? (target.timeline ? "Журнал проекта" : "Открыть проект") : "Карточка события");
  return <>
    <button type="button" className={trigger ? target.kind==="operation"?"r7-event-open":"s61-resource" : undefined}
      onClick={() => { show(target); dialog.current?.showModal(); }}>
      {trigger ? <>{trigger}<R3Icon name="go" size={16} /></> : label}
    </button>
    <dialog ref={dialog} aria-label={label} onClose={event => {
      // React forwards nested dialog close events to the parent cards.
      if (event.target === event.currentTarget) show(undefined);
    }}
      style={{ width: "min(92vw, 36rem)", maxHeight: "88dvh", padding: 12, boxSizing: "border-box",
        color: "inherit", background: "var(--r3-soft)", border: 0, borderRadius: 14, overflowWrap: "anywhere" }}>
      {opened && <DestinationCard key={String(audit)} target={opened} audit={audit} back={() => dialog.current?.close()} />}
    </dialog>
  </>;
}

function DestinationCard({ target, audit, back }: { target: Destination; audit: boolean; back: () => void }) {
  const { t, locale } = usePlatformText();
  const { subjectId } = useSession();
  const [card, set] = useState<React.ReactNode>();
  const [error, fail] = useState<TextKey>();
  useEffect(() => {
    let current = true;
    async function read() {
      if (target.kind === "ticket") {
        const context = await request<Context>("context");
        if (!subjectId || context.subject_id !== subjectId || !validRights(context.rights) ||
            !context.rights.includes("registry.read") || context.support_available !== true) return;
        return <PlatformSupport locale={locale} back={back} subjectId={subjectId}
          initial={{ tenant_id: target.project, ticket_id: target.id }} />;
      }
      if (target.kind === "operation") {
        if (!audit) return;
        const row = await readOperation(target.id, target.project);
        return <OperationCard initial={row} back={back} changed={target.changed} />;
      }
      if (target.kind === "bot") {
        return <BotRegistry nested audit={audit} linked={target.bot} back={back} />;
      }
      if (target.kind === "event") {
        const { actor, seq } = target.event;
        if (!audit || !Number.isSafeInteger(seq + 1)) return;
        const [event] = await readAudit({ ...allEvents, actor }, seq + 1);
        if (event?.seq !== seq || event.target !== target.event.target) return;
        return <EventCard registry event={event} back={back} backLabel="← Назад" />;
      }
      if (target.kind === "project") {
        const data = await request<Page>("projects", { project_id: target.id, limit: 1, offset: 0 });
        const row = data.items[0];
        if (data.total !== 1 || data.items.length !== 1 || row.project_id !== target.id ||
            typeof row.name !== "string" || typeof row.status !== "string" ||
            (row.owner_subject_id != null && typeof row.owner_subject_id !== "string")) return;
        return <Browse nested timeline={target.timeline} initial={row} audit={audit} back={back} />;
      }
      if (target.kind === "user") {
        const data = await request<Page<VerifiedUser>>("users", { q: target.id.slice(8), limit: 1, offset: 0 });
        const user = data.items[0];
        if (data.total !== 1 || data.items.length !== 1 || !validUser(user) || user.subject_id !== target.id) return;
        const context = await request<Context>("context");
        if (!subjectId || context.subject_id !== subjectId || !validRights(context.rights) || !context.rights.includes("registry.read")) return;
        return <Directory initial={user} audit={audit && context.rights.includes("audit.read")}
          support={context.support_available === true} back={back} />;
      }
      const data = await request<Page<RegistryResource>>("resource_registry", {
        resource_id: target.id, offset: 0, ...(target.group && { resource_type: "GROUP" }),
      });
      const row = data.items[0];
      if (data.total !== 1 || data.items.length !== 1 || row.resource_id !== target.id ||
          row.project_id !== target.project || typeof row.name !== "string" ||
          !(row.resource_type === "GROUP" || (!target.group && row.resource_type === "CHANNEL"))) return;
      return <>
        <button onClick={back}><span aria-label={t("Назад")}>‹</span></button>
        <div className="s2-binding"><h2>{row.name}</h2><BindingBadge status={row.facts?.binding} /></div>
        <ResourceFacts audit={audit} item={row} />
        <Related audit={audit} target={{ kind: "project", id: row.project_id }} />
        <Related audit={audit} target={{ kind: "project", id: row.project_id, timeline: true }} />
      </>;
    }
    read().then((result) => {
      if (current) result ? set(result) : fail("Объект недоступен.");
    }).catch((err) => { if (current) fail(message(err)); });
    return () => { current = false; };
  }, [target, audit, subjectId, locale]);
  return card ?? <>
    <button onClick={back}><span aria-label={t("Назад")}>‹</span></button>
    {error ? <p role="alert">{t(error)}</p> : <p role="status">{t("Загружаем…")}</p>}
  </>;
}

function ResourceRegistry({ audit, back, initialKind }: {
  audit: boolean;
  back: () => void;
  initialKind: string;
}) {
  const { t, locale } = usePlatformText();
  const [term, search] = useState("");
  const [query, setQuery] = useState({ kind: initialKind, offset: 0 });
  const [page, setPage] = useState<Page<RegistryResource>>();
  const [error, fail] = useState<TextKey | "">("");
  const [project, setProject] = useState<Item>();
  const [busy, wait] = useState(false);
  const rememberResource=useR7Return(!!project,!!page);
  const [expandedIds, setExpandedIds] = useState<Set<string>>(() => new Set());
  function toggleResource(id: string) {
    setExpandedIds(previous => {
      const next = new Set(previous);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }
  function load(kind: string, offset = 0) {
    setPage(undefined);
    fail("");
    setQuery({ kind, offset });
  }
  function resume() {
    setProject(undefined);
    load(query.kind, query.offset);
  }
  useEffect(() => {
    let current = true;
    const { kind, offset } = query;
    request<Page<RegistryResource>>("resource_registry", {
      offset, ...(kind && { resource_type: kind }),
    }).then((data) => {
      if (!Array.isArray(data.items) || data.offset !== offset || data.limit !== 25 ||
          !Number.isSafeInteger(data.total) || data.total < 0 ||
          data.items.length !== Math.min(25, Math.max(0, data.total - offset)) ||
          data.next_offset !== (offset + 25 < data.total ? offset + 25 : null) ||
          !data.items.every((row) => typeof row.name === "string" && typeof row.project_name === "string" &&
            typeof row.resource_id === "string" && row.resource_id && typeof row.project_id === "string" &&
            row.project_id && (row.resource_type === "GROUP" || row.resource_type === "CHANNEL") &&
            (!kind || row.resource_type === kind))) throw Error();
      if (current) setPage(data);
    }).catch((e) => { if (current) fail(message(e)); });
    return () => { current = false; };
  }, [query]);
  async function openProject(id: string) {
    wait(true);
    try {
      const data = await request<Page>("projects", { project_id: id, limit: 1, offset: 0 });
      const row = data.items[0];
      if (data.total !== 1 || data.items.length !== 1 || row.project_id !== id ||
          typeof row.name !== "string" || typeof row.status !== "string" ||
          (row.owner_subject_id != null && typeof row.owner_subject_id !== "string")) throw Error();
      rememberResource(); setProject(row);
    } catch (e) {
      setPage(undefined);
      fail(message(e));
    } finally {
      wait(false);
    }
  }
  const needle = term.trim().toLocaleLowerCase();
  const visible = page?.items.filter(row => [row.name, row.project_name, row.resource_id,
    row.project_id, row.facts?.bot?.bot_id].some(value => typeof value === "string" &&
      value.toLocaleLowerCase().includes(needle)));
  useEffect(() => {
    // Пустое состояние во время загрузки не сбрасывает раскрытие.
    if (!page) return;
    const ids = new Set(page.items.filter(row =>
      [row.name, row.project_name, row.resource_id, row.project_id,
        row.facts?.bot?.bot_id].some(value =>
          typeof value === "string" &&
          value.toLocaleLowerCase().includes(needle)))
      .map(row => row.resource_id));
    setExpandedIds(previous => {
      const next = new Set([...previous].filter(id => ids.has(id)));
      return next.size === previous.size ? previous : next;
    });
  }, [page, needle]);
  if (project) return <Browse initial={project} audit={audit} back={resume} />;
  return <section className="r4-section" data-r4-level="resources"><div className="s2-head">
    <button data-r4-back className="r4-back r7-back" aria-label={t("Назад")} onClick={back}><span aria-label={t("Назад")}>‹</span></button>
    <R82RegistryTitle title={t("Группы и каналы")}
      disabled={busy} refresh={() => load(query.kind, query.offset)}
      help={locale === "ru"
        ? "Права показаны на момент последней проверки. Нажмите на заголовок группы или канала, чтобы раскрыть или свернуть карточку. Откройте привязку, чтобы увидеть историю."
        : "Permissions reflect the last check. Select a group or channel heading to expand or collapse its card. Open the binding for its history."} /></div>
    <div className="s2-line">
      <input type="search" value={term} maxLength={128} onChange={e => search(e.target.value)}
        aria-label={locale === "ru" ? "Поиск на странице" : "Search this page"}
        placeholder={locale === "ru" ? "Имя или ID" : "Name or ID"} />
      <R7Filter values={[query.kind]} disabled={busy} apply={v=>load(v[0])}
        fields={[[t("Тип ресурса"),[["GROUP",t("Группа")],["CHANNEL",t("Канал")]]]]} />
    </div>
    <small className="r71-scope">{locale === "ru" ? "Поиск на странице · Тип по всему реестру" : "Search this page · Type across registry"}{query.kind && " · " + t(query.kind === "GROUP" ? "Группа" : "Канал")}</small>
    {error ? <p role="alert">{t(error)}</p> : (!page || busy) && <p role="status">{t("Загружаем…")}</p>}
    {page?.total === 0 && <p>{t("Записей нет")}</p>}
    {needle && visible && <p role="status">{locale === "ru" ? "На странице" : "On this page"} · {visible.length}</p>}
    {(needle || query.kind) && <button type="button" className="r4-secondary" disabled={busy}
      onClick={() => { search(""); if (query.kind) load("", 0); }}>
      {locale === "ru" ? "Сбросить условия" : "Clear filters"}
    </button>}
    <div className="r6-list s6-list">{visible?.map((row) => {
      const expanded = expandedIds.has(row.resource_id);
      const binding = row.facts?.binding;
      const state = binding && Object.hasOwn(bindingStates, binding)
        ? binding as keyof typeof bindingStates : "UNKNOWN";
      const resourceType = row.resource_type === "GROUP" ? t("Группа") : t("Канал");
      return <article className="at-box r82-resource" key={row.resource_id}>
        <button type="button" className="r82-resource-toggle"
          aria-expanded={expanded}
          onClick={() => toggleResource(row.resource_id)}>
          <span className="r82-resource-name">
            <strong>{row.name || row.resource_id}</strong>
            <small>{resourceType} · {row.project_name}</small>
          </span>
          <span className="r82-resource-state">
            <span className="s2-badge" data-state={state}>
              {t(bindingStates[state])}
            </span>
            <svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16"
              fill="none" stroke="currentColor" strokeWidth="1.8"
              strokeLinecap="round" strokeLinejoin="round">
              <path d={expanded ? "M3 10l5-5 5 5" : "M3 6l5 5 5-5"} />
            </svg>
          </span>
        </button>
        {row.facts?.expired && row.facts.binding === "ACTIVE" &&
          <small className="r7-warn">{locale === "ru"
            ? "Нужна повторная проверка прав"
            : "Permissions need rechecking"}</small>}
        {expanded && <div className="r82-resource-body r6-stack">
          <div className="s2-binding">
            <span>{locale === "ru" ? "Привязка бота" : "Bot binding"}</span>
            <BindingBadge status={row.facts?.binding} />
          </div>
          <ResourceFacts audit={audit} item={row} />
          <Related audit={audit} target={{ kind: "project", id: row.project_id, timeline: true }} />
          <button type="button" disabled={busy}
            onClick={() => openProject(row.project_id)}>{t("Открыть проект")}</button>
        </div>}
      </article>;
    })}</div>
    {query.offset > 0 && <button disabled={busy} onClick={() => load(query.kind, query.offset - 25)}>{t("Предыдущая страница")}</button>}
    {page?.next_offset != null && <button disabled={busy} onClick={() => load(query.kind, page.next_offset!)}>{t("Следующая страница")}</button>}
  </section>;
}

function Browse({
  projectStatus,
  timeline,
  initial,
  audit,
  back,
  owner,
}: {
  audit: boolean;
  back: () => void;
  projectStatus?: "ACTIVE" | "STAGED";
  owner?: string;
  initial?: Item;
  timeline?: boolean;
  nested?: boolean;
}) {
  const { t, locale } = usePlatformText();
  const [project, setProject] = useState<Item | null>(null);
  const [team, showTeam] = useState(false);
  const [mode, setMode] = useState<BrowseMode>("projects");
  const [page, setPage] = useState<Page | null>(null);
  const [query, setQuery] = useState("");
  const [draft, saveDraft] = useDraft("search");
  const [search, setSearch] = useState(owner || initial ? "" : draft);
  const [dates,setDates]=useState(["",""]);
  const rememberProject=useR7Return(!!project,!!page);
  useEffect(()=>()=>{latest.current++},[]);
  async function people(q:string) {
    const data=await request<Page<VerifiedUser>>("users",{
      ...(/^\d+$/.test(q)?{q}:q.startsWith("@")?{telegram_username:q.slice(1)}:{name_query:q}),
      offset:0,limit:10
    });
    if(!Array.isArray(data.items)||data.items.length>10||!data.items.every(validUser))throw Error();
    return data.items.map(x=>[x.subject_id,personLabel(x)]);
  }
  const [ownerFilter, setOwnerFilter] = useState("");
  const positions = useRef(
    new Map<BrowseMode, { q: string; offset: number; search: string }>(),
  );
  const latest = useRef(0);
  function navigate(next: BrowseMode, row: Item | null) {
    showTeam(false);
    if (next === mode) return; if(mode==='projects')rememberProject();
    positions.current.set(mode, {
      q: query,
      offset: page?.offset ?? 0,
      search,
    });
    if (mode === "projects") {
      positions.current.delete("resources");
      positions.current.delete("timeline");
    }
    const prior = positions.current.get(next);
    setSearch(prior?.search ?? "");
    void load(next, row, prior?.q, prior?.offset);
  }
  const [error, fail] = useState<TextKey | "">("");
  const [busy, wait] = useState(true);
  async function load(
    operation: BrowseMode,
    row: Item | null,
    q = "",
    offset = 0,
    filterOwner = ownerFilter, range=dates,
  ) {
    const selectedOwner = owner || filterOwner;
    if (operation === "projects") setOwnerFilter(filterOwner);
    if (operation === "timeline" && !audit) return;
    if (owner && row && row.owner_subject_id !== owner) return;
    const requestNumber = ++latest.current;
    setMode(operation);
    setProject(row);
    setQuery(q);
    wait(true);
    fail("");
    setPage(null);
    try {
      const dateMode=operation==="projects" && range.some(Boolean);
      const wanted=offset;
      if(dateMode)offset=0;
      const matches:Item[]=[];
      let expected:number|undefined;
      const seen=new Set<string>();
      for(;;){
      const data = await request<Page>(operation, {
        ...(operation === "projects" && projectStatus ? {project_status:projectStatus} : {}),
        ...(row ? { project_id: row.project_id } : {}),
        ...(operation === "projects" && selectedOwner
          ? { owner_subject_id: selectedOwner }
          : {}),
        ...(q ? { q:operation==="timeline"?actionSearch(q):q } : {}),
        offset,
        limit: 25,
      });
      if (
        !Array.isArray(data.items) ||
        data.offset !== offset ||
        data.limit !== 25 ||
        (operation === "projects" && projectStatus && data.items.some(i=>i.status!==projectStatus)) ||
        data.items.length !== Math.min(25, Math.max(0, data.total - offset)) ||
        (operation === "projects" &&
          selectedOwner &&
          data.items.some((i) => i.owner_subject_id !== selectedOwner)) ||
        !Number.isSafeInteger(data.total) ||
        data.total < 0 ||
        data.next_offset !== (offset + 25 < data.total ? offset + 25 : null) ||
        !data.items.every(
          (i) =>
            typeof i.project_id === "string" &&
            (i.owner_subject_id == null || typeof i.owner_subject_id === "string") &&
            (!row || row.project_id === i.project_id) &&
            i.project_id.trim() !== "" &&
            (timestamp(i.created_at) ||
              (operation === "projects" &&
                i.status === "STAGED" &&
                i.created_at === null)) &&
            (operation !== "projects" ||
              i.activated_at == null ||
              timestamp(i.activated_at)) &&
            (operation === "timeline"
              ? typeof i.command_id === "string" &&
                typeof i.event_id === "string" && i.event_id.trim() !== "" &&
                (i.resource_id == null || typeof i.resource_id === "string")
              : typeof i.name === "string") &&
            (operation === "resources"
              ? typeof i.resource_id === "string" &&
                typeof i.resource_type === "string"
              : true) &&
            typeof (i.status ?? i.state) === "string",
        )
      )
        throw Error();
        if(latest.current!==requestNumber)return;
        if(!dateMode){setPage(data);break}
        if(expected!==undefined&&expected!==data.total)throw Error();
        expected=data.total;
        for(const item of data.items){
          if(seen.has(item.project_id))throw Error();
          seen.add(item.project_id);
          if(!timestamp(item.created_at))continue;
          const date=new Date(item.created_at*1000).toISOString().slice(0,10);
          if((!range[0]||date>=range[0])&&(!range[1]||date<=range[1]))matches.push(item);
        }
        if(data.next_offset===null){
          const start=Math.min(wanted,Math.max(0,Math.ceil(matches.length/25)-1)*25);
          setPage({...data,items:matches.slice(start,start+25),offset:start,total:matches.length,
            next_offset:start+25<matches.length?start+25:null});
          break;
        }
        offset=data.next_offset;
      }
    } catch (e) {
      if (latest.current === requestNumber)
        fail(
          owner &&
            operation === "projects" &&
            !(e as { httpStatus?: number })?.httpStatus
            ? "Не удалось проверить принадлежность проектов."
            : message(e),
        );
    } finally {
      if (latest.current === requestNumber) wait(false);
    }
  }
  useEffect(() => {
    if (initial) void load(timeline && audit ? "timeline" : "resources", initial);
    else void load("projects", null);
  }, []);
  const captions: Record<string, string> = {
    ACTIVE: t("Активен"),
    ARCHIVED: locale === "ru" ? "В архиве" : "Archived",
    PAUSED: locale === "ru" ? "На паузе" : "Paused",
    QUEUED: t("В очереди"), RUNNING: t("Выполняется"), UNKNOWN: t("Результат неизвестен"),
    CONFIRMED: t("Подтверждено"), CANCELLED: t("Отменена"),
    STAGED: t("Подготовка"),
    VERIFIED: t("Подтверждено"),
    DISABLED: t("Отключён"),
    FAILED: t("Ошибка"),
    PENDING: t("В ожидании"),
    COMPLETED: t("Завершено"),
    SUCCEEDED: t("Выполнено"),
  };
  return (
    <section className="r4-section" data-r4-level={project ? "project" : "projects"}><div className="s2-head">
      <button data-r4-back
        className="r4-back r7-back" aria-label={t("Назад")}
        onClick={() => (project && !initial ? navigate("projects", null) : back())}
        disabled={busy}
      >
        <span aria-label={t("Назад")}>‹</span>
      </button>
      <R3Title title={project?.name ?? (owner ? t("Проекты пользователя") : t("Проекты платформы"))}
        help={locale === "ru" ? "Откройте проект для просмотра команды и подключений. Журнал доступен с правом аудита."
          : "Open a project for team and connection details. History requires audit access."} /></div>
      {owner && !project && <p>{t("Владелец —")} {readableSubject(owner)}</p>}
      {project && (
        <section className="at-box r82-project">
          <strong className="r82-project-status">{captions[project.status ?? project.state!] ?? project.status ?? project.state ?? t("нет данных")}</strong>
          <p className="r82-owner">{t("Владелец —")} <bdi>{project.owner_subject_id ? readableSubject(project.owner_subject_id) : t("нет данных")}</bdi></p>
          {!team && page && !query && <small>{mode === "timeline" ? t("Журнал") : (locale==="ru"?"Группы и каналы":"Groups and channels")} · {page.total}</small>}
          {project.owner_subject_id && <div className="r82-owner-link">
            <Related audit={audit} target={{
              kind: "user", id: project.owner_subject_id, label: "Открыть владельца",
            }} />
          </div>}
          <RecordDetails compact lines={[`${t("Код проекта —")} ${project.project_id}`,
            project.owner_subject_id ?? "", project.version != null ? `${t("Версия записи —")} ${project.version}` : "",
            timestamp(project.created_at) ? t("Создан — ") + new Date(project.created_at * 1000).toLocaleString(locale) : t("Дата создания не указана"),
            timestamp(project.activated_at) ? t("Активирован —") + " " + new Date(project.activated_at * 1000).toLocaleString(locale) : ""]} />
        </section>
      )}
      {project && (
        <div className="at-tabs r4-tabs">
          <button disabled={busy} aria-pressed={team} onClick={() => showTeam(true)}>{locale==="ru"?"Команда":"Team"}</button>
          <button
            disabled={busy}
            aria-pressed={!team && mode === "resources"}
            onClick={() => navigate("resources", project)}
          >
            {locale==="ru"?"Группы и каналы":"Groups and channels"}
          </button>
          {audit && (
            <button
              disabled={busy}
              aria-pressed={!team && mode === "timeline"}
              onClick={() => navigate("timeline", project)}
            >
              {t("Журнал")}
            </button>
          )}
        </div>
      )}
      {team && project && <ProjectTeam project={project} audit={audit} />}
      <div className="r4-section" hidden={team}>
      {project && page?.diagnostics_project === project.project_id && (
        <ProjectDiagnostics key={project.project_id + mode} projectId={project.project_id}
          events={mode === "timeline" ? page.items : []} />
      )}

      <form
        className="at-box"
        key={mode}
        onSubmit={(e) => {
          e.preventDefault();
          if (!busy)
            void load(
              mode,
              project,
              String(new FormData(e.currentTarget).get("q") ?? "").trim(),
              0, ownerFilter,
            );
        }}
      >
        <div className="s2-search">
          <input aria-label={t("Поиск по названию, коду или статусу")}
            placeholder={mode==="timeline"?(locale==="ru"?"Действие или код":"Action or code"):locale === "ru" ? "Имя или код" : "Name or ID"}
            value={search}
            onChange={(e) => {
              setSearch(e.target.value);
              if (!owner && mode === "projects") saveDraft(e.target.value);
            }}
            name="q"
            type="search"
            maxLength={128}
          />
          <button className="r4-primary" disabled={busy}>{t("Найти")}</button>
          {mode==="projects"&&!owner&&<small className="r71-scope">{locale==="ru"?"Поиск по всему реестру":"Search entire registry"}</small>}
          {mode==="projects"&&!owner&&<R7Filter disabled={busy}
            values={[ownerFilter,...dates]} people={people} fields={[]}
            apply={v=>{setDates(v.slice(1));void load(mode,project,query,0,v[0],v.slice(1))}}/>}
        </div>
        {mode==="projects"&&dates.some(Boolean)&&<small>{locale==="ru"
          ?"Дата создания, UTC. Черновики без даты исключены."
          :"Creation date, UTC. Undated drafts excluded."}</small>}
        {(query || search) && <button type="button" className="r4-secondary" disabled={busy} onClick={() => {
          setSearch(""); if (!owner && mode === "projects") saveDraft(""); void load(mode, project, "");
        }}>{t("Сбросить поиск")}</button>}
      </form>
      {busy && <p role="status">{t("Загружаем…")}</p>}
      {error && (
        <section className="at-box" role="alert">
          <p>{error && t(error)}</p>
          <button onClick={() => void load(mode, project, query)}>
            {t("Обновить")}
          </button>
        </section>
      )}
      {page && (
        <>
          <p role="status">
            {page.total?t("Найдено записей — ")+page.total:mode==="resources"&&!query
              ?locale==="ru"?"После подключения здесь появятся группы и каналы проекта и сведения о привязках ботов."
              :"Connected groups and channels will appear here with bot binding information."
              :t("Записей нет")}
          </p>
          <div className="r6-list s6-list">{page.items.map((i) => mode === "projects" ? (
            <button className="s2-project" key={i.project_id} onClick={() => navigate("resources", i)}>
              <span><strong>{i.name}</strong>
                {i.owner_subject_id && <small>{t("Владелец —")} {readableSubject(i.owner_subject_id)}</small>}
              </span>
              <span className="s2-badge" data-state={i.status ?? i.state}>{captions[i.status ?? i.state!] ?? i.status ?? i.state ?? t("нет данных")}</span>
              <span aria-hidden="true">›</span>
            </button>
          ) : (
            <article
              className={mode==="timeline"?"at-box r82-event":"at-box"}
              key={i.event_id ?? i.resource_id ?? i.project_id}
            >
              {mode==="timeline"?<Related audit={audit} trigger={<R7Event row={i}/>}
                target={{kind:"operation",id:i.event_id!,project:i.project_id}}/>:<>
                <div className="s2-binding"><strong>{i.name}</strong><BindingBadge status={i.facts?.binding}/></div>
                <p>{captions[i.status??i.state!]??i.status??i.state}</p>
              {mode === "resources" && <ResourceFacts audit={audit} item={i} />}
              {i.resource_id && <Related audit={audit}
                target={{ kind: "resource", project: i.project_id, id: i.resource_id }} />}
              {i.created_at !== null ? (
                <p>
                  <DateLabel seconds={i.created_at} />
                </p>
              ) : (
                <p>{t("Дата создания не указана")}</p>
              )}</>}
            </article>
          ))}</div>
          {page.offset > 0 && (
            <button
              onClick={() =>
                void load(mode, project, query, Math.max(0, page.offset - 25))
              }
            >
              {t("Предыдущая страница")}
            </button>
          )}
          {page.next_offset !== null && (
            <button
              onClick={() => void load(mode, project, query, page.next_offset!)}
            >
              {t("Следующая страница")}
            </button>
          )}
        </>
      )}
      </div>
    </section>
  );
}

export type R7OverviewDependencies = { usePlatformText: typeof usePlatformText; request: typeof request };
const Overview = createOverview({ usePlatformText, request });

const participationRoles: Record<string, TextKey> = {
  ADMIN: "Администратор", MODERATOR: "Модератор", MEMBER: "Участник",
};

type UserLinks = {
  offset: number;
  next_offset: number | null;
  items: { binding_id?: string; resource_id?: string; version?: number; kind: "BOT" | "GROUP"; id: string; name?: string; project: string; project_id: string; owner: boolean }[];
};

function UserProjectLinks({ id, audit }: { id: string; audit: boolean }) {
  return <>
    <Related audit={audit} target={{ kind: "project", id }} />
    {audit && <Related audit={audit} target={{ kind: "project", id, timeline: true }} />}
  </>;
}

function LinkedResources({ subject, audit }: { subject: string; audit: boolean }) {
  const { t, locale } = usePlatformText();
  const ru = locale === "ru";
  const [links, set] = useState<UserLinks>();
  const [busy, loading] = useState(false);
  const [error, fail] = useState<TextKey>();
  useEffect(() => { void load(0); }, [subject]);
  async function load(offset: number) {
    loading(true);
    set(undefined);
    fail(undefined);
    try {
      const page = await request<Page<VerifiedUser>>("users", {
        q: subject.slice(8), limit: 1, offset: 0, links_offset: offset,
      });
      const user = page.items[0];
      const data = user?.links;
      if (!validUser(user) || user.subject_id !== subject || !data || data.offset !== offset ||
          !Array.isArray(data.items) || data.items.length > 25 ||
          (data.next_offset !== null && (data.next_offset !== offset + 25 || data.items.length !== 25)) ||
          !data.items.every((item) => typeof item.owner === "boolean" &&
            typeof item.project === "string" && typeof item.project_id === "string" &&
            typeof item.id === "string" && (item.kind === "BOT" ? /^[0-9]{1,20}$/.test(item.id)
              : item.kind === "GROUP" && typeof item.name === "string"))) {
        fail("нет данных");
      } else set(data);
    } catch (err) {
      fail(message(err));
    } finally {
      loading(false);
    }
  }
  return (
    <section className="stack-sm" aria-label={t("Связанные боты и группы")}>
      <div className="s2-line">
        <h2>{t("Связанные боты и группы")}</h2>
        <button className="r4-secondary" disabled={busy} onClick={() => void load(0)}>{t("Обновить")}</button>
      </div>
      {busy && <p role="status">{t("Загружаем…")}</p>}
      {error && <p role="alert">{t(error)}</p>}
      {links && <>
        <small>{t("Активные привязки ботов и группы в действующих проектах пользователя.")}</small>
        {!links.items.length && <p>{t("Доступных связей нет.")}</p>}
        <div className="r6-list s6-list s61-links">{links.items.map(item => {
          const bot = item.kind === "BOT";
          const kind = t(bot ? "Бот" : "Группа");
          const name = (typeof item.name === "string" && item.name.trim()) || kind + " · " + item.id;
          const status = bot ? (ru ? "Привязка активна" : "Active binding")
            : (ru ? "Проект активен" : "Active project");
          const target: Destination | undefined = !bot
            ? { kind: "resource", id: item.id, project: item.project_id, group: true }
            : item.binding_id && item.resource_id && item.version ? { kind: "bot", bot: {
                binding_id: item.binding_id, resource_id: item.resource_id, version: item.version,
                status: "ACTIVE", project_id: item.project_id, bot_id: item.id,
              }} : undefined;
          const summary = <>
            <R3Icon name={bot ? "bot" : "team"} size={18} />
            <span className="s61-copy">
              <strong>{name}</strong>
              <small>{kind} · {item.project}</small>
              <small className="s61-status">{status}</small>
            </span>
          </>;
          return <article key={JSON.stringify([item.kind, item.project_id, item.id])}>
            {target ? <Related audit={audit} target={target} trigger={summary} /> : <>
              <div className="s61-resource">{summary}</div>
              <small>{t("Карточка бота недоступна. Проверьте ресурсы проекта.")}</small>
            </>}
            <details>
              <summary>{ru ? "Действия проекта" : "Project actions"}</summary>
              <small>{item.project} · {t(item.owner ? "Владелец" : "Участник")}</small>
              <div className="s61-actions"><UserProjectLinks audit={audit} id={item.project_id} /></div>
              <RecordDetails lines={[item.id,item.project_id]} />
            </details>
          </article>;
        })}</div>
        {links.offset > 0 && <button onClick={() => void load(links.offset - 25)}>{t("Предыдущая страница")}</button>}
        {links.next_offset !== null && <button onClick={() => void load(links.next_offset!)}>{t("Следующая страница")}</button>}
      </>}
    </section>
  );
}

type PlanPage = {
  offset: number;
  next_offset: number | null;
  items: {
    project_id: string;
    name: string;
    tier: "FREE" | "PRO" | "ENTERPRISE";
    default_plan: boolean;
    rules: number[];
    resources: number[];
    exports: number[];
  }[];
};

// The directory identifies the owner. Only the actor's live portal projection
// can authorize plan management for the selected project.
function ActiveProjectPlans({ actor, enter }: { actor: string; enter?: () => void }) {
  const { locale } = usePlatformText();
  const home = useHome();
  const session = useSession();
  const project = home.activeProject;
  const ru = locale === "ru";
  if (!session.authenticated || !session.operatorUI || actor !== session.subjectId ||
      home.viewState !== "READY" || home.isOffline || home.lastError ||
      home.homeContext?.subject_id !== actor || project?.state !== "ACTIVE" ||
      project.project_id !== home.activeProjectId || project.project_id !== home.homeContext.active_project_id)
    return <p>{ru ? "Для сравнения тарифов выберите доступный проект в личном пространстве."
      : "Select an available project in your personal workspace to compare plans."}</p>;
  if (!["portal.plan.read","portal.read","portal.plan.manage","CR-19.portal.projection.v1","CR-03.entitlements.read.v1"].some(id => home.hasPermittedAction(id)))
    return <p>{ru ? "Для просмотра квот выберите проект с правом чтения тарифа." : "Select a project with plan read access to see quotas."}</p>;
  if (enter) return <R3Row icon="graph" title={ru ? "Сравнение тарифов и квоты" : "Compare plans and quotas"}
    detail={project.name || project.project_id} onClick={enter} />;
  return <AdminPlanScope.Provider value={{ project: project.name || project.project_id, change:false }}>
    <PlansView locale={locale} activeTenantId={project.project_id} subjectId={actor} permittedActions={[]} />
  </AdminPlanScope.Provider>;
}

function CardPlanAccess({ actor, subject, project, fixture, enter }: {
  actor: string; subject: string; project: string; fixture: string; enter: (actions: string[]) => void;
}) {
  const { locale, t } = usePlatformText();
  const [actions, setActions] = useState<string[]>();
  const [error, fail] = useState<TextKey>();
  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    void fetchPortalProjection(project, { signal }).then(({ result }) => {
      const plan = result.entitlements;
      const rights = result.permitted_actions;
      if (signal.aborted || result.subject_id !== actor || result.tenant_id !== project ||
          plan?.tenant_id !== project || plan.plan_id !== fixture ||
          plan.billing_payments_enabled !== false || plan.entitlement_grants_admin_rights !== false ||
          !Number.isSafeInteger(plan.version) || plan.version < 1 || !validRights(rights) ||
          !rights.includes("portal.plan.read") || !rights.includes("portal.plan.manage")) return;
      setActions(rights);
    }).catch(err => { if (!signal.aborted) fail(message(err)); });
    return () => controller.abort();
  }, [actor, project, fixture]);
  if (error) return <p role="alert">{t(error)}</p>;
  return actions ? <button className="r4-primary" onClick={() => enter(actions)}>
    {locale === "ru" ? "Тестовый тариф проекта" : "Test project plan"}
  </button> : null;
}

function UserPlans({ subject, audit, autoLoad, editable = false, directory }: {
  directory?: { identity: string; back: () => void };
  subject: string; audit: boolean; autoLoad?: boolean; editable?: boolean;
}) {
  const { t, locale } = usePlatformText();
  const [editing, editPlan] = useState<{ id:string; name:string; actions:string[] }>();
  const [page, set] = useState<PlanPage>();
  const home = useHome();
  const session = useSession();
  const actor = session.subjectId;
  const selected = home.activeProject;
  const active = session.authenticated && session.operatorUI && actor &&
    home.viewState === "READY" && !home.isOffline && !home.lastError &&
    home.homeContext?.subject_id === actor && selected?.state === "ACTIVE" &&
    selected.project_id === home.activeProjectId && selected.project_id === home.homeContext.active_project_id
    ? selected.project_id : null;
  const fixture = active === "proj-alpha" ? "pol-alpha-plan" : active === "proj-beta" ? "pol-beta-plan" : null;
  const [busy, loading] = useState(false);
  const [error, fail] = useState<TextKey>();
  async function load(offset: number) {
    loading(true);
    set(undefined);
    fail(undefined);
    try {
      const result = await request<Page<VerifiedUser>>("users", {
        q: subject.slice(8), limit: 1, offset: 0, plans_offset: offset,
      });
      const user = result.items[0];
      const plans = user?.plans;
      if (!validUser(user) || user.subject_id !== subject || !plans || plans.offset !== offset ||
          !Array.isArray(plans.items) || plans.items.length > 25 ||
          new Set(plans.items.map(item => item.project_id)).size !== plans.items.length ||
          (plans.next_offset !== null && (plans.next_offset !== offset + 25 || plans.items.length !== 25)) ||
          !plans.items.every((item) => typeof item.project_id === "string" && typeof item.name === "string" &&
            typeof item.default_plan === "boolean" && ["FREE", "PRO", "ENTERPRISE"].includes(item.tier))) {
        fail("нет данных");
      } else set(plans);
    } catch (err) {
      fail(message(err));
    } finally {
      loading(false);
    }
  }
  useEffect(() => {
    if (autoLoad) void load(0);
  }, [autoLoad, subject]);
  function usage(pair: number[]) {
    return Array.isArray(pair) && pair.length === 2 && pair.every((n) => Number.isSafeInteger(n) && n >= 0)
      ? pair.join(" / ") : t("нет данных");
  }
  function planHeader(back: () => void) {
    return <>
      <div className="s2-head">
        <button data-r4-back className="r4-back r7-back" aria-label={t("Назад")} onClick={back}><span aria-label={t("Назад")}>‹</span></button>
        <h2>{locale === "ru" ? "Тарифы" : "Plans"}</h2>
      </div>
      {directory && <strong>{directory.identity}</strong>}
    </>;
  }
  if (editing && editable && actor && active === editing.id && fixture) {
    return <section data-r4-level="client-plan" className="r4-section">
      {planHeader(() => { editPlan(undefined); void load(page?.offset ?? 0); })}
      <AdminPlanScope.Provider value={{project: editing.name, change:true}}>
        <UserCardTestPlan standalone locale={locale} activeTenantId={active} ownedProjectId={editing.id}
          subjectId={actor} cardSubjectId={subject} permittedActions={editing.actions} />
      </AdminPlanScope.Provider>
    </section>;
  }
  return (
    <section className="stack-sm" aria-label={t("Тарифы и лимиты")}>
      {directory && planHeader(directory.back)}
      <button disabled={busy} onClick={() => void load(0)}>{t(autoLoad ? "Обновить тарифы и лимиты" : "Тарифы и лимиты")}</button>
      {busy && <p role="status">{t("Загружаем…")}</p>}
      {error && <p role="alert">{t(error)}</p>}
      {page && <>
        <small>{t("Действующие проекты во владении пользователя. Указаны расход и лимит каждого проекта.")}</small>
        {!page.items.length && <p>{t("Нет доступных сведений о тарифах.")}</p>}
        <div className="r6-list s6-list">{page.items.map((plan) => (
          <article key={plan.project_id} style={{ overflowWrap: "anywhere" }}>
            <details className="s6-record" open={active === plan.project_id}><summary><span><strong>{plan.name}</strong>
              <small>{t(plan.default_plan ? "Тариф по умолчанию" : "Действующий тариф")}</small></span>
              <span className="s2-badge">{plan.tier}</span></summary>
            <p>{t("Правила")} — {usage(plan.rules)}</p>
            <p>{t("Ресурсы")} — {usage(plan.resources)}</p>
            <p>{t("Экспорт за сутки")} — {usage(plan.exports)}</p>
            <div className="stack-xs"><UserProjectLinks id={plan.project_id} audit={audit} /></div>
            {editable && actor && fixture && active === plan.project_id && !plan.default_plan &&
              <CardPlanAccess key={JSON.stringify([session.sessionId, actor, subject, active])}
                actor={actor} subject={subject} project={plan.project_id} fixture={fixture}
                enter={actions => editPlan({id:plan.project_id, name:plan.name, actions})} />}
            </details>
          </article>
        ))}</div>
        {page.offset > 0 && <button onClick={() => void load(page.offset - 25)}>{t("Предыдущая страница")}</button>}
        {page.next_offset !== null && <button onClick={() => void load(page.next_offset!)}>{t("Следующая страница")}</button>}
      </>}
    </section>
  );
}

const ticketStates: Record<string, TextKey> = {
  OPEN: "Открыто", ASSIGNED: "Назначено", ESCALATED: "Передано выше",
  CLOSED: "Закрыто", REOPENED: "Открыто повторно",
};

type TicketPage = {
  offset: number;
  next_offset: number | null;
  items: { id: string; project: string; title: string; state: string; updated: number }[];
};

type StaffNotes = {
  project: string; ticket: string; version: number; notes: string[]; can_note: boolean;
};

function TicketNotes({ subject, item }: { subject: string; item: TicketPage["items"][number] }) {
  const { locale, t } = usePlatformText();
  const { subjectId } = useSession();
  const ru = locale === "ru";
  const [data, set] = useState<StaffNotes>();
  const [draft, edit] = useState("");
  const [error, fail] = useState<TextKey>();
  const [busy, wait] = useState(false);
  const pending = useRef(false);
  async function load(save = false) {
    const body = draft.trim();
    if (pending.current || (save && (!data?.can_note || !body))) return;
    pending.current = true;
    wait(true);
    set(undefined);
    fail(undefined);
    try {
      if (save && data) {
        const { result } = await replySupportTicket(item.project, {
          ticketId: item.id, visibility: "INTERNAL", expectedVersion: data.version, body,
        });
        const saved = result.ticket;
        if (saved.ticket_id !== item.id || saved.tenant_id !== item.project ||
            saved.version !== data.version + 1 || !result.message_id ||
            !saved.messages.some(m => m.message_id === result.message_id && m.author_subject_id === subjectId &&
              m.visibility === "INTERNAL" && m.body === body)) throw Error();
        edit("");
      }
      const result = await request<Page<VerifiedUser>>("users", {
        q: subject.slice(8), limit: 1, offset: 0, note_ticket: item.id,
      });
      const user = result.items[0];
      const notes = user?.staff_notes;
      if (result.total !== 1 || result.items.length !== 1 || !validUser(user) || user.subject_id !== subject ||
          !notes || notes.project !== item.project || notes.ticket !== item.id ||
          !Number.isSafeInteger(notes.version) || notes.version < 1 || typeof notes.can_note !== "boolean" ||
          !Array.isArray(notes.notes) || !notes.notes.every(n => typeof n === "string")) throw Error();
      set(notes);
    } catch (e) {
      fail(message(e));
    } finally {
      pending.current = false;
      wait(false);
    }
  }
  if (!subjectId || subjectId === subject) return null;
  return <section className="stack-sm">
    <button disabled={busy} onClick={() => void load()}>{ru ? "Служебные заметки обращения" : "Internal ticket notes"}</button>
    {busy && <p role="status">{t("Загружаем…")}</p>}
    {error && <p role="alert">{t(error)}</p>}
    {data && <>
      {!data.notes.length && <p>{ru ? "Заметок пока нет" : "No notes yet"}</p>}
      {data.notes.map((note,i) => <p key={i} style={{ whiteSpace: "pre-wrap" }}>{note}</p>)}
      {data.can_note && <form className="ft-command" onSubmit={e => { e.preventDefault(); void load(true); }}>
        <label>{ru ? "Только для команды поддержки" : "Support staff only"}
          <textarea rows={3} maxLength={2048} value={draft} onChange={e => edit(e.target.value)} />
        </label>
        <button disabled={!draft.trim()}>{ru ? "Добавить заметку" : "Add note"}</button>
      </form>}
    </>}
  </section>;
}

function TicketHistory({ subject }: { subject: string }) {
  const { t } = usePlatformText();
  const [page, set] = useState<TicketPage>();
  const [busy, loading] = useState(false);
  const [error, fail] = useState<TextKey>();
  useEffect(() => { void load(0); }, [subject]);
  async function load(offset: number) {
    loading(true);
    set(undefined);
    fail(undefined);
    try {
      const result = await request<Page<VerifiedUser>>("users", {
        q: subject.slice(8), limit: 1, offset: 0, tickets_offset: offset,
      });
      const user = result.items[0];
      const data = user?.tickets;
      if (!validUser(user) || user.subject_id !== subject || !data || data.offset !== offset ||
          !Array.isArray(data.items) || data.items.length > 20 ||
          (data.next_offset !== null && (data.next_offset !== offset + 20 || data.items.length !== 20)) ||
          !data.items.every((item) => typeof item.id === "string" && typeof item.project === "string" &&
            typeof item.title === "string" && Object.hasOwn(ticketStates, item.state))) {
        fail("нет данных");
      } else set(data);
    } catch (err) {
      fail(message(err));
    } finally {
      loading(false);
    }
  }
  return (
    <section className="stack-sm" aria-label={t("История обращений")}>
      <button disabled={busy} onClick={() => void load(0)}>{t("История обращений")}</button>
      {busy && <p role="status">{t("Загружаем…")}</p>}
      {error && <p role="alert">{t(error)}</p>}
      {page && <>
        {!page.items.length && <p>{t("Нет доступных обращений.")}</p>}
        <div className="r6-list s6-list">{page.items.map((item) => (
          <article key={item.id} style={{ overflowWrap: "anywhere" }}>
            <strong>{item.title}</strong>
            <p>{item.project} · {item.id} · {t(ticketStates[item.state])}</p>
            {timestamp(item.updated) && <DateLabel seconds={item.updated} />}
            <Related audit={false} target={{ kind: "ticket", project: item.project, id: item.id }} />
            <TicketNotes subject={subject} item={item} />
          </article>
        ))}</div>
        {page.offset > 0 && <button onClick={() => void load(page.offset - 20)}>{t("Предыдущая страница")}</button>}
        {page.next_offset !== null && <button onClick={() => void load(page.next_offset!)}>{t("Следующая страница")}</button>}
      </>}
    </section>
  );
}

function UserActions({ subject }: { subject: string }) {
  const { t } = usePlatformText();
  const [rows, set] = useState<Event[]>();
  const [busy, loading] = useState(false);
  const [error, fail] = useState<TextKey>();
  useEffect(() => { void load(); }, [subject]);
  async function load(before?: number) {
    loading(true);
    fail(undefined);
    try {
      const page = await readAudit({ ...allEvents, actor: subject }, before);
      set(before ? [...(rows ?? []), ...page] : page);
      more(page.length === 100);
    } catch (err) {
      set(undefined);
      more(false);
      fail(message(err));
    } finally {
      loading(false);
    }
  }
  const [hasMore, more] = useState(false);
  return (
    <section className="stack-sm" aria-label={t("Действия пользователя в журнале")}>
      <button disabled={busy} onClick={() => void load()}>{t("Действия пользователя в журнале")}</button>
      {busy && <p role="status">{t("Загружаем…")}</p>}
      {error && <p role="alert">{t(error)}</p>}
      {rows?.length === 0 && <p>{t("Действий пока нет.")}</p>}
      <div className="r6-list s6-list">{rows?.map((event) => (
        <article key={event.seq} style={{ overflowWrap: "anywhere" }}>
          <strong>{t(eventTitles[event.operation])} · #{event.seq}</strong>
          <p>{t("Получатель —")} {readableSubject(event.target)}</p>
          <DateLabel seconds={Math.floor(Date.parse(event.occurred_at) / 1000)} />
          <Related audit target={{ kind: "event", event }} />
        </article>
      ))}</div>
      {hasMore && <button disabled={busy} onClick={() => void load(rows?.at(-1)?.seq)}>
        {t("Показать более ранние")}
      </button>}
    </section>
  );
}

type VerifiedUser = {
  display_name?: string;
  public_handle?: string;
  telegram_username?: string;
  staff_notes?: StaffNotes;
  tickets?: TicketPage;
  plans?: PlanPage;
  links?: UserLinks;
  participation?: { items: { id: string; name: string; role: string }[]; more: boolean };
  registered_at?: number | null;
  last_activity_at?: number | null;
  identity_state?: string | null;
  owned_projects?: number;
  subject_id: string;
  global_owner: boolean;
  admin_status: Admin["status"] | null;
  version: number;
};
function hasProfile(
  u: VerifiedUser,
): u is VerifiedUser & { registered_at: number; owned_projects: number } {
  return (
    timestamp(u.registered_at) &&
    typeof u.owned_projects === "number" &&
    Number.isSafeInteger(u.owned_projects) &&
    u.owned_projects >= 0
  );
}
function validUser(u: VerifiedUser) {
  return (
    u &&
    typeof u.subject_id === "string" &&
    u.subject_id.trim() !== "" &&
    typeof u.global_owner === "boolean" &&
    Number.isSafeInteger(u.version) &&
    (u.admin_status === null
      ? u.version === 0
      : typeof u.admin_status === "string" &&
        Object.hasOwn(states, u.admin_status) &&
        u.version > 0)
  );
}
const pageSize = 10;
type AccessState = { subject_id: string; version: number; restricted: boolean; reason: string | null };

function UserAccess({ subject }: { subject: string }) {
  const { t, locale } = usePlatformText();
  const ru = locale === "ru";
  const [current, setCurrent] = useState<AccessState>();
  const [reason, setReason] = useState("");
  const [confirm, preview] = useState(false);
  const [busy, pending] = useState(false);
  const [error, fail] = useState("");
  useEffect(() => { void submit(); }, [subject]);
  async function submit() {
    if (busy || (current && !confirm)) return;
    pending(true);
    fail("");
    try {
      const next = await request<AccessState>(
        !current ? "user_restriction" : current.restricted ? "unrestrict_user" : "restrict_user",
        { target_id: subject, ...(current && { expected_version: current.version }),
          ...(current && !current.restricted && { reason: reason.trim() }) },
      );
      if (next.subject_id !== subject || !Number.isSafeInteger(next.version) || next.version < 0 ||
          typeof next.restricted !== "boolean" ||
          (next.restricted ? typeof next.reason !== "string" || !next.reason.trim() : next.reason !== null) ||
          (current && (next.version !== current.version + 1 || current.restricted === next.restricted)))
        throw new Error();
      setCurrent(next);
      setReason("");
    } catch (e) {
      setCurrent(undefined);
      fail(t(message(e)));
    } finally {
      pending(false);
      preview(false);
    }
  }
  const action = current?.restricted ? (ru ? "Снять ограничение" : "Lift restriction")
    : (ru ? "Ограничить доступ" : "Restrict access");
  return <section className="at-box">
    {error && <p role="alert">{error}</p>}
    {!current ? <button disabled={busy} onClick={submit}>{ru ? "Проверить ограничение" : "Check restriction"}</button> :
      <>
        <p role="status">{current.restricted ? (ru ? "Доступ ограничен" : "Access restricted")
          : (ru ? "Ограничения нет" : "No restriction")}</p>
        {current.restricted ? <p>{current.reason}</p> :
          <label>{ru ? "Причина ограничения · обязательно" : "Reason for restriction · required"}
            <input required maxLength={256} placeholder={ru ? "Укажите основание" : "Explain the restriction"} disabled={confirm} value={reason} onChange={e => setReason(e.target.value)} />
          </label>}
        {confirm ? <>
          <p>{action} · {readableSubject(subject)}?</p>
          <small>{ru ? "Изменение затронет доступ к платформе." : "This change affects platform access."}</small>
          <button className="r4-danger" disabled={busy} onClick={submit}>{ru ? "Подтвердить" : "Confirm"}</button>
          <button disabled={busy} onClick={() => preview(false)}>{ru ? "Отмена" : "Cancel"}</button>
        </> : <button className="r4-danger" disabled={!current.restricted && !reason.trim()} onClick={() => preview(true)}>{action}</button>}
      </>}
  </section>;
}

function Directory({
  hiring = false, period, days = 7,
  plansFirst = false,
  manageAccess,
  initial,
  support,
  audit,
  back,
  changeRow,
  change,
  canGrant,
  grant,
}: {
  back: () => void;
  audit: boolean;
  hiring?: boolean;
  plansFirst?: boolean;
  period?: "active" | "new";
  days?: StatsPeriod;
  manageAccess?: string;
  initial?: VerifiedUser;
  support: boolean;
  changeRow?: (user: VerifiedUser) => Admin | undefined;
  change?: (row: Admin, op: "change" | "revoke", user: VerifiedUser) => void;
  canGrant?: (user: VerifiedUser) => boolean;
  grant?: (user: VerifiedUser) => void;
}) {
  const { t, locale } = usePlatformText();
  const [search, setSearch] = useState("");
  const [byName, mode] = useState(false);
  const invalidHandle = search.trim().startsWith("@") && !(byName
    ? /^@[a-zA-Z0-9_]{3,24}$/ : /^@[a-zA-Z0-9_]{1,32}$/).test(search.trim());
  const [query, load] = useState({ q: "", offset: 0, name: false });
  const [page, set] = useState<Page<VerifiedUser>>();
  const [error, fail] = useState<TextKey | "">("");
  const [selected, open] = useState<VerifiedUser | undefined>(initial);
  const [projects, showProjects] = useState(false);
  const [roleFilter, filterRole] = useState("");
  const [sort, sortBy] = useState("server");
  const ru = locale === "ru";
  const rememberUser=useR7Return(!!selected,!!page);
  const [area, visit] = useState<"links" | "tickets" | "history" | "plans" | "access" | "participation">();
  const [windowFilter, setWindow] = useState(period);
  const { q, offset } = query;
  function go(q: string, offset = 0, name = query.name) {
    set(undefined);
    fail("");
    open(undefined);
    setSearch(q);
    mode(name);
    load({ q, offset, name });
  }
  useEffect(() => {
    let current = true;
    if (initial) return;
    const status = Object.entries(states).find(
      ([, label]) => t(label).toLowerCase() === q.toLowerCase(),
    )?.[0];
    request<Page<VerifiedUser> & StatsReply & { user_window?: string }>("users", {
      ...(windowFilter ? { ...statsParams(days), user_window: windowFilter } :
          query.name ? { name_query: q } : q.startsWith("@") ? { telegram_username: q.slice(1) } : q ? { q: status ?? q } : {}),
      offset,
      limit: pageSize,
    })
      .then((data) => {
        if (!current) return;
        if (windowFilter && (!matchesPeriod(data,days) || data.user_window !== windowFilter)) {
          fail("Сервер не подтвердил фильтр периода. Возможно, эта версия сервера не поддерживает отбор по периоду. Выберите «Все даты».");
          return;
        }
        if (
          !Array.isArray(data.items) ||
          data.offset !== offset ||
          data.limit !== pageSize ||
          !Number.isSafeInteger(data.total) ||
          data.total < 0 ||
          data.items.length !==
            Math.min(pageSize, Math.max(0, data.total - offset)) ||
          data.next_offset !==
            (offset + pageSize < data.total ? offset + pageSize : null) ||
          !data.items.every(validUser) ||
          (!query.name && q.startsWith("@") && (data.total > 1 ||
            !data.items.every(u => u.telegram_username === q.slice(1).toLowerCase()))) ||
          (query.name && !data.items.every(u => typeof u.display_name === "string" &&
            (q.startsWith("@")
              ? u.public_handle === q.toLowerCase() && u.display_name.split(/\s+/).some(
                  token => token.toLowerCase() === q.toLowerCase())
              : u.display_name.toLowerCase().includes(q.toLowerCase())))) ||
          new Set(data.items.map((u) => u.subject_id)).size !==
            data.items.length
        )
          throw Error();
        if (current) set(data);
      })
      .catch((e) => {
        if (current) fail(windowFilter && [400, 422].includes(e?.httpStatus)
          ? "Сервер не подтвердил фильтр периода. Возможно, эта версия сервера не поддерживает отбор по периоду. Выберите «Все даты»." : message(e));
      });
    return () => {
      current = false;
    };
  }, [query, windowFilter, days]);
  const busy = !page && !error;
  function role(u: VerifiedUser) {
    return u.global_owner
      ? "Владелец платформы"
      : u.admin_status === "active" || u.admin_status === "suspended"
        ? "Администратор"
        : "Пользователь";
  }
  if (selected && projects && hasProfile(selected))
    return (
      <Browse
        owner={selected.subject_id}
        audit={audit}
        back={() => showProjects(false)}
      />
    );
  const extended = !!page?.items.length && page.items.every(hasProfile);
  const visible = (page?.items ?? []).filter(u => !roleFilter || role(u) === roleFilter);
  if (sort === "id")
    visible.sort((a, b) =>
      a.subject_id.localeCompare(b.subject_id, locale, { numeric: true }),
    );
  if (extended && (sort === "new" || sort === "projects")) {
    const key = sort === "new" ? "registered_at" : "owned_projects";
    visible.sort((a, b) => b[key]! - a[key]!);
  }
  const verified = selected && /^subj-tg-[1-9][0-9]{0,19}$/.test(selected.subject_id);
  const identity = selected && personLabel(selected);
  function badges(u: VerifiedUser) {
    return <span className="s2-badges">
      <span><R3Icon name="user" size={14} />{t(role(u))}</span>
      <span>{u.identity_state === "ESTABLISHED" ? <><R3Icon name="shield" size={14} />{ru ? "Подтверждён" : "Verified"}</>
        : (ru ? "Подтверждение неизвестно" : "Verification unknown")}</span>
      {u.admin_status && u.admin_status !== "active" && <span>{t(states[u.admin_status])}</span>}
    </span>;
  }
  if (selected && verified && area === "plans") return (
    <section className="r4-section" data-r4-level="plans">
      <UserPlans editable subject={selected.subject_id} audit={audit} autoLoad
        directory={{ identity: personLabel(selected), back: () => visit(undefined) }} />
    </section>
  );
  if (selected && area) return <section className="r4-section" data-r4-level={area}>
    <div className="s2-head"><button className="r4-back r7-back" aria-label={t("Назад")} data-r4-back onClick={() => visit(undefined)}><span aria-label={t("Назад")}>‹</span></button>
      <h2>{identity}</h2></div>
    {area === "participation" && <>
          <h2>{t("Участие в других проектах")}</h2>
          {selected.participation?.items.length
            ? selected.participation.items.map((project) => (
                <div className="stack-xs" key={project.id}><p>{project.name} · {project.id} · {Object.hasOwn(participationRoles, project.role)
                  ? t(participationRoles[project.role]) : t("нет данных")}</p>
                  <UserProjectLinks audit={audit} id={project.id} />
                </div>
              ))
            : <p>{t("Нет доступных сведений об участии")}</p>}
          {selected.participation?.more && <p>{t("Показаны первые 25 проектов")}</p>}
    </>}
    {verified && <>
      {area === "access" && manageAccess && manageAccess !== selected.subject_id && !selected.global_owner && <UserAccess subject={selected.subject_id} />}
      {area === "tickets" && support && <TicketHistory subject={selected.subject_id} />}
      {area === "history" && audit && <UserActions subject={selected.subject_id} />}
      {area === "links" && <LinkedResources audit={audit} subject={selected.subject_id} />}
    </>}
  </section>;
  return (
    <section className={selected ? "r4-section" : "r4-section r51 admin51-users"} data-r4-level={selected ? "user" : "directory"}>
      <div className="s2-head">
      <button data-r4-back
        className="r4-back r7-back" aria-label={t("Назад")}
        onClick={selected && !initial ? () => open(undefined) : back}
      >
        <span aria-label={t("Назад")}>‹</span>
      </button>
      {selected ? <h1>{identity}</h1> : <R3Title title={hiring ? (ru ? "Выбор сотрудника" : "Choose staff member") : plansFirst ? t("Найти клиента") : (ru ? "Пользователи" : "Users")}
            help={locale === "ru" ? "Выберите поиск по Telegram или по опубликованному профилю. Откройте пользователя для просмотра проектов."
              : "Search Telegram identities or published profiles. Open a user to view projects."} />}
      </div>
      {selected ? (
        <section className="at-box" style={{ minWidth: 0, overflowWrap: "anywhere" }}>
          {badges(selected)}
          <details><summary>{ru ? "Подробная информация" : "Detailed information"}</summary>
          <p>
            {t("Регистрация —")}{" "}
            {timestamp(selected.registered_at)
              ? <DateLabel seconds={selected.registered_at} />
              : t("нет данных")}
          </p>
          <p>
            {t("Последняя активность в приложении —")}{" "}
            {timestamp(selected.last_activity_at) &&
              (!timestamp(selected.registered_at) || selected.last_activity_at >= selected.registered_at)
              ? <DateLabel seconds={selected.last_activity_at} />
              : t("нет данных")}
          </p>
            {verified && <p>Telegram ID · {selected.subject_id.slice(8)}</p>}
            {typeof selected.telegram_username === "string" && selected.telegram_username && <p>Telegram · @{selected.telegram_username.replace(/^@/, "")}</p>}
            {selected.public_handle && <p>GENEZIS · {selected.public_handle}</p>}
            {verified && selected.identity_state === "ESTABLISHED" && <p>{t("Вход через Telegram подтверждён")}</p>}
          </details>
          <div className="s2-links r6-list">
            {hasProfile(selected) && <R3Row icon="box" title={ru ? "Собственные проекты" : "Owned projects"}
              detail={t("Проектов во владении —") + " " + selected.owned_projects} onClick={() => showProjects(true)} />}
            <R3Row icon="team" title={t("Участие в других проектах")} onClick={() => visit("participation")} />
            {verified && <>
              <R3Row icon="bot" title={t("Связанные боты и группы")} onClick={() => visit("links")} />
              {support && <R3Row icon="chat" title={ru ? "Обращения в поддержку" : "Support tickets"} onClick={() => visit("tickets")} />}
              {audit && <R3Row icon="log" title={t("Действия пользователя в журнале")} onClick={() => visit("history")} />}
              <R3Row icon="graph" title={t("Тарифы и лимиты")} onClick={() => visit("plans")} />
              {manageAccess && manageAccess !== selected.subject_id && !selected.global_owner &&
                <R3Row icon="shield" title={ru ? "Доступ пользователя" : "User access"} onClick={() => visit("access")} />}
            </>}
          </div>
          {changeRow?.(selected) && <details className="s2-risk">
            <summary>{ru ? "Управление ролью" : "Manage role"}</summary>
            {selected.admin_status === "active" && <button onClick={() => {
              const row = changeRow?.(selected);
              if (row) change?.(row, "change", selected);
            }}>{t("Изменить права")}</button>}
            <button className="r4-danger" onClick={() => {
              const row = changeRow?.(selected);
              if (row) change?.(row, "revoke", selected);
            }}>{t(actions.revoke)}</button>
          </details>}
          {canGrant?.(selected) && (
            <button onClick={() => grant?.(selected)}>
              {t("Назначить администратором")}
            </button>
          )}
        </section>
      ) : (
        <>

          <form
            className="at-box"
            onSubmit={(e) => {
              e.preventDefault();
              if (!busy && !invalidHandle && (!byName || search.trim())) {
                setWindow(undefined);
                filterRole("");
                go(search.trim(), 0, byName);
              }
            }}
          >
            <div className="s2-search">
              <input type="search" aria-label={ru ? "Поиск пользователей" : "Find users"}
                placeholder={byName ? (ru ? "Имя или @ник" : "Name or @ID") : (ru ? "ID или @ник" : "ID or @name")}
                maxLength={128} disabled={busy} value={search} onChange={e => setSearch(e.target.value)} />
              <button className="r4-primary" disabled={busy || invalidHandle || (byName && !search.trim())}>{t("Найти")}</button>
              <small className="r71-scope">{ru?"Поиск по всему реестру":"Search entire registry"}</small>
              <R7Filter disabled={busy}
                values={[windowFilter??"",byName?"profile":"",roleFilter,sort==="server"?"":sort]}
                fields={[
                  [(ru?"Период по реестру":"Registry period")+" · "+periodLabel(days,ru),
                    [["active",t("Активные пользователи")],["new",t("Новые пользователи")]]],
                  [ru?"Искать по":"Search by",[["profile",ru?"Имя или @ник GENEZIS":"GENEZIS profile"]]],
                  [t("Роль на странице"),(["Владелец платформы","Администратор","Пользователь"] as const).map(r=>[r,t(r)])],
                  [t("Сортировка на странице"),[["id",t("По идентификатору")],
                    ...(extended?[["new",t("Сначала новые")],["projects",t("Больше проектов")]]:[])]]
                ]}
                apply={([w,n,r,s])=>{
                  const next=w==="active"||w==="new"?w:undefined;
                  if(next!==windowFilter){setWindow(next);go("",0,false)}
                  mode(!!n);filterRole(r);sortBy(s||"server");
                }}/>
            </div>
            {invalidHandle && !byName && <p role="alert">{locale === "ru"
              ? "После @ допустимы латинские буквы, цифры и знак подчёркивания, до 32 символов."
              : "Use up to 32 letters (A–Z), digits or underscores after @."}</p>}
            {invalidHandle && byName && <p role="alert">{locale === "ru"
              ? "После @ укажите от 3 до 24 латинских букв, цифр или знаков подчёркивания."
              : "Use 3–24 letters (A–Z), digits or underscores after @."}</p>}
            {windowFilter && <small>{locale === "ru" ? "Поиск сбросит период." : "Searching clears the period."}</small>}

            {q && (
              <button type="button" disabled={busy} onClick={() => go("", 0, false)}>
                {t("Сбросить поиск")}
              </button>
            )}
          </form>
          {busy && <p role="status">{t("Загружаем пользователей…")}</p>}
          {error && (
            <section className="at-box" role="alert">
              <p>{error && t(error)}</p>
              <button onClick={() => go(q)}>{t("Повторить")}</button>
            </section>
          )}
          {page && (
            <>
              <p className="r51-meta" role="status">
                {page.items.length
                  ? roleFilter
                    ? (ru ? "На странице" : "On this page") + " · " + visible.length + " / " + page.items.length
                    : (ru ? "Найдено" : "Found") + " · " + page.total +
                      (page.total > pageSize ? ` · ${offset + 1}–${offset + page.items.length}` : "")
                  : offset
                    ? t("Список изменился. Вернитесь на первую страницу.")
                    : q || windowFilter
                      ? t("По запросу ничего не найдено.")
                      : t("Подтверждённых пользователей пока нет.")}
              </p>
              {page.items.length > 0 && !visible.length && <p>{ru ? "На странице нет совпадений. Измените фильтры." : "No matching rows on this page. Adjust filters."}</p>}
              {visible.length > 0 && <div className="r51-list admin51-people r6-list">
                {visible.map(u => {
                  const name = typeof u.display_name === "string" ? u.display_name.trim() : "";
                  const tag = typeof u.telegram_username === "string" && u.telegram_username
                    ? "@" + u.telegram_username.replace(/^@/, "") : "";
                  const id = [tag || u.public_handle, readableSubject(u.subject_id)].filter(Boolean).join(" · ");
                  const platformRole = u.global_owner ? "owner"
                    : u.admin_status === "active" || u.admin_status === "suspended" ? "admin" : "user";
                  const exception = u.admin_status === "revoked" || u.admin_status === "suspended";
                  return <button type="button" className="r51-row r6-row" key={u.subject_id} data-subject={u.subject_id}
                    onClick={() => { rememberUser(); open(u); if (plansFirst) visit("plans"); }}>
                    <span className="admin51-copy">
                      <span className="r51-title" dir="auto">{name || id}</span>
                      {name && name !== id && <span className="r51-meta" dir="auto">{id}</span>}
                    </span>
                    {u.identity_state === "ESTABLISHED" && <span className="admin51-verified" role="img"
                      aria-label={ru ? "Учётная запись подтверждена" : "Verified account"}
                      title={ru ? "Учётная запись подтверждена" : "Verified account"}>
                      <R3Icon name="shield" size={14} />
                    </span>}
                    <span className="admin51-role">
                      <span className="r51-chip" data-role={platformRole}
                        title={t(role(u))}>{platformRole === "owner" ? (ru ? "Владелец" : "Owner")
                          : platformRole === "admin" ? (ru ? "Админ" : "Admin") : t(role(u))}</span>
                      {exception && <span className="r51-meta admin51-exception">
                        {u.admin_status === "revoked" ? (ru ? "Роль отозвана" : "Role revoked")
                          : (ru ? "Приостановлен" : "Suspended")}
                      </span>}
                    </span>
                    <R3Icon name="go" size={16} />
                  </button>;
                })}
              </div>}
              {offset > 0 && (
                <button
                  onClick={() =>
                    go(q, page.items.length ? offset - pageSize : 0)
                  }
                >
                  {page.items.length
                    ? t("Предыдущая страница")
                    : t("Первая страница")}
                </button>
              )}
              {page.next_offset !== null && (
                <button onClick={() => go(q, page.next_offset!)}>
                  {t("Следующая страница")}
                </button>
              )}
              <button onClick={() => go(q)}>{t("Обновить список")}</button>
            </>
          )}
        </>
      )}
    </section>
  );
}

const eventTitles: Record<Operation, TextKey> = {
  grant: "Администратор назначен",
  change: "Права изменены",
  suspend: "Доступ приостановлен",
  resume: "Доступ возобновлён",
  revoke: "Доступ отозван",
} as const;
function accessSummary(row: Admin, t: Translate) {
  if (row.status !== "active") return t(states[row.status]);
  return (
    t(states.active) + " · " +
    row.rights.map((r) => t(labels[r as keyof typeof labels])).join(", ")
  );
}

function ReviewButton({ seq, actor, done }: {
  seq: number;
  actor: string;
  done: (seq: number, actor: string) => void;
}) {
  const { t } = usePlatformText();
  const [pending, setPending] = useState(false);
  const [error, fail] = useState<TextKey | "">("");
  async function review() {
    if (pending) return;
    setPending(true);
    try {
      const result = await request<{ event_seq: number; reviewer: string }>(
        "review", { event_seq: seq },
      );
      if (result.event_seq !== seq || result.reviewer !== actor) throw Error();
      done(seq, actor);
    } catch (err) {
      fail(message(err));
    }
  }
  return error ? <p role="alert">{t(error)}</p> : (
    <button disabled={pending} onClick={review}>{t("Отметить проверенным")}</button>
  );
}

async function readAudit(criteria: AuditFilter, before?: number) {
  const params = auditParams(criteria);
  const rows = await request<Event[]>("audit", { ...params, ...(before && { before }) });
  if (
    !Array.isArray(rows) ||
    rows.length > 100 ||
    !rows.every(
      (e, index) =>
        Number.isSafeInteger(e.seq) &&
        e.seq > 0 &&
        e.seq < (index ? rows[index - 1].seq : (before ?? Infinity)) &&
        typeof e.target === "string" &&
        typeof e.actor === "string" &&
        (e.reviewer == null || typeof e.reviewer === "string") &&
        Object.hasOwn(actions, e.operation) &&
        typeof e.occurred_at === "string" && Number.isFinite(Date.parse(e.occurred_at)) &&
        (!criteria.actor || e.actor === criteria.actor) &&
        (!criteria.recipient || e.target === criteria.recipient) &&
        (params.from_secs == null || Date.parse(e.occurred_at) >= params.from_secs * 1000) &&
        (params.until_secs == null || Date.parse(e.occurred_at) < params.until_secs * 1000) &&
        validAdmin(e.result) &&
        e.result.subject_id === e.target &&
        (e.previous == null ||
          (validAdmin(e.previous) &&
            e.previous.subject_id === e.target &&
            e.previous.version + 1 === e.result.version)),
    )
  )
    throw Error();
  return rows;
}

function EventCard({ event, back, backLabel, registry, children }: {
  children?: React.ReactNode;
  registry: boolean;
  event: Event;
  back: () => void;
  backLabel: TextKey;
}) {
  const { t, locale } = usePlatformText();
  return (
    <article data-r4-level="event" className="at-box">
      <div className="s2-head"><button data-r4-back className="r4-back r7-back" aria-label={t("Назад")} title={t(backLabel)} onClick={back}><span aria-label={t("Назад")}>‹</span></button>
        <h2>{t("Карточка события")}</h2></div>
      <p>{t("Номер события —")} {event.seq}</p>
      <strong>{t(eventTitles[event.operation])}</strong>
      <p><time dateTime={event.occurred_at}>{new Date(event.occurred_at).toLocaleString(locale)}</time></p>
      <p>{t("Автор —")} {readableSubject(event.actor)}</p>
      {registry && <Related audit target={{ kind: "user", id: event.actor, label: "Открыть автора" }} />}
      {registry && <Related audit target={{ kind: "user", id: event.target, label: "Открыть получателя" }} />}
      <p>{t("Получатель —")} {readableSubject(event.target)}</p>
      <p>{t("До изменения —")} {event.previous ? accessSummary(event.previous, t) : t("нет данных")}</p>
      <p>{t("После изменения —")} {accessSummary(event.result, t)}</p>
      <p>{t("Версия записи —")} {event.result.version}</p>
      {event.reviewer && <p>{t("Проверил сотрудник —")} {readableSubject(event.reviewer)}</p>}
      {children}
    </article>
  );
}

function RecentEvents({onAll}: {onAll: () => void}) {
  const { t, locale } = usePlatformText();
  const [rows, setRows] = useState<Event[]>();
  const [error, fail] = useState<TextKey>();
  const [expanded, expand] = useState(false);
  const [selected, select] = useState<Event>();
  useEffect(() => {
    let current = true;
    readAudit(allEvents)
      .then((events) => { if (current) setRows(events.slice(0, 5)); })
      .catch((err) => { if (current) fail(message(err)); });
    return () => { current = false; };
  }, []);
  if (selected) {
    return <EventCard registry event={selected} back={() => select(undefined)} backLabel="← К последним событиям" />;
  }
  return (
    <section className="stack-sm" aria-label={t("Последние события")}>
      <div className="r7-recent"><h3>{t("Последние события")}</h3><button type="button" className="at-link" onClick={onAll}>{locale === "ru" ? "Весь журнал →" : "Full log →"}</button></div>
      {error ? <p role="alert">{t(error)}</p> : !rows ? <p role="status">{t("Загружаем…")}</p>
        : !rows.length ? <p>{t("Действий пока нет.")}</p>
        : <div className="r51-list r6-list">{rows.slice(0, expanded ? 5 : 2).map((event) => (
          <button className="r51-row r6-row" key={event.seq} onClick={() => select(event)}>
            <span style={{flex:1, textAlign:"start"}}>
              <span className="r51-title">{t(eventTitles[event.operation])}</span>
              <span className="r51-meta s61-event"><span>{readableSubject(event.target)}</span><time dateTime={event.occurred_at}>
                {new Date(event.occurred_at).toLocaleString(locale === "en" ? "en-US" : "ru-RU", {day:"numeric",month:"short",year:"numeric",hour:"2-digit",minute:"2-digit"})}
              </time></span>
            </span>
            <R3Icon name="go" size={16} />
          </button>
        ))}</div>}
      {rows && rows.length > 2 && <button className="r4-secondary" aria-expanded={expanded} onClick={() => expand(!expanded)}>
        {expanded ? (locale === "ru" ? "Свернуть" : "Collapse") : (locale === "ru" ? "Ещё события" : "More events") + " · " + (rows.length-2)}
      </button>}
    </section>
  );
}

const activitySources = {
  settings_changes: ["Изменение настроек", "Settings changes"],
  rule_publications: ["Публикация правил", "Rule publications"],
  operations: ["Выполнение операций", "Operations"],
  failed_operations: ["Ошибки", "Errors"],
  ticket_history: ["Обращения", "Support tickets"],
} as const;
type ActivitySource = keyof typeof activitySources;
type Activity = OperationRow | {
  id: string; project: string; status: string; at_secs: number;
  actor?: string; version?: number; created?: number;
};

function validActivity(row: Activity, source: ActivitySource) {
  if ("event_id" in row) return validOperation(row) &&
    (source === "operations" || (source === "failed_operations" && row.state === "FAILED"));
  if (![row.id, row.project, row.status].every(v => typeof v === "string" && v.trim()) ||
      !timestamp(row.at_secs)) return false;
  if (source === "ticket_history") return timestamp(row.created) && row.created <= row.at_secs;
  if (typeof row.actor !== "string" || !row.actor.trim()) return false;
  return source === "settings_changes" ? row.status === "COMMITTED" :
    source === "rule_publications" && row.status === "PUBLISHED" &&
    Number.isSafeInteger(row.version) && (row.version ?? 0) > 0;
}

function ActivityHistory({ include, source, offset, move }: {
  include: (time: number, ...values: (string | null | undefined)[]) => boolean;
  source: ActivitySource; offset: number; move: (offset: number) => void;
}) {
  const { t, locale } = usePlatformText();
  const en = locale === "en";
  const [page, set] = useState<Pick<Page<Activity>, "items" | "total" | "offset" | "limit">>();
  const [error, fail] = useState<TextKey>();
  const [revision, refresh] = useState(0);
  const limit = source === "ticket_history" ? 20 : 25;
  useEffect(() => {
    let current = true;
    request<NonNullable<typeof page>>(source, { offset }).then(data => {
      if (!Array.isArray(data.items) || data.offset !== offset || data.limit !== limit ||
          !Number.isSafeInteger(data.total) || data.total < 0 ||
          data.items.length !== Math.min(limit, Math.max(0, data.total - offset)) ||
          !data.items.every(row => validActivity(row, source))) throw Error();
      if (current) set(data);
    }).catch(e => { if (current) fail(message(e)); });
    return () => { current = false; };
  }, [source, offset, revision, limit]);
  const visible = page?.items.filter(row => "event_id" in row
    ? include(row.created_at, row.event_id, row.command_id, row.project_id, row.resource_id)
    : include(row.at_secs, row.id, row.project, row.actor));
  return <section className="ft-command" data-testid="activity-history" style={{ overflowWrap: "anywhere" }}>
    <h3>{activitySources[source][en ? 1 : 0]}</h3>
    {source === "failed_operations" && <p>{en ? "Failed operations by creation time" : "Операции со статусом ошибки по времени создания"}</p>}
    {error ? <p role="alert">{t(error)}</p> : !page ? <p role="status">{t("Загружаем…")}</p>
      : !visible?.length && <p>{t("Событий по запросу нет.")}</p>}
    <div className="r6-list s6-list">{visible?.map((row, index) => (
      <article className="at-box" key={index}>
        {"event_id" in row ? <>
          <Related audit trigger={<R7Event row={row}/>} target={{kind:"operation",id:row.event_id,project:row.project_id}}/>
        </> : <>
          <strong>{row.id}{row.version && ` · v${row.version}`}</strong>
          <p>{t("Код проекта —")} {row.project}</p>
          {row.actor && <><p>{t("Автор —")} {readableSubject(row.actor)}</p>
            <Related audit target={{ kind: "user", id: row.actor, label: "Открыть автора" }} /></>}
          {row.created && <p>{en ? "Created" : "Создано"} · <DateLabel seconds={row.created} /></p>}
          <p>{source === "ticket_history" && (en ? "Updated · " : "Обновлено · ")}<DateLabel seconds={row.at_secs} /></p>
          <p>{t("Состояние —")} {row.status}</p>
          <Related audit target={{ kind: "project", id: row.project }} />
          {source === "ticket_history" && <Related audit target={{ kind: "ticket", project: row.project, id: row.id }} />}
        </>}
      </article>
    ))}</div>
    {offset > 0 && <button onClick={() => move(offset - limit)}>{t("Предыдущая страница")}</button>}
    {page && offset + limit < page.total && <button onClick={() => move(offset + limit)}>{t("Следующая страница")}</button>}
    <button disabled={!page && !error} onClick={() => {
      set(undefined); fail(undefined); refresh(v => v + 1);
    }}>{t("Обновить")}</button>
  </section>;
}

const historySources = {
  ...activitySources,
  registrations: ["Регистрация пользователей", "User registrations"],
  project_creations: ["Создание проектов", "Project creation"],
  appointments: ["Назначение сотрудников", "Staff appointments"],
  rights_changes: ["Изменение полномочий", "Permission changes"],
  connections: ["Подключение ресурсов", "Resource connections"],
} as const;
type HistorySource = keyof typeof historySources;
type HistoryFact = {
  id: string; at_secs: number; project?: string;
  action?: Operation; seq?: number; actor?: string;
};

function ObjectHistory({ include, source, offset, move, open }: {
  include: (time: number, ...values: (string | null | undefined)[]) => boolean;
  source: HistorySource; offset: number; move: (offset: number) => void;
  open: (subject: string) => void;
}) {
  const { t, locale } = usePlatformText();
  const [rows, set] = useState<HistoryFact[]>();
  const [error, fail] = useState<TextKey>();
  const [revision, refresh] = useState(0);
  useEffect(() => {
    let current = true;
    const staff = source === "appointments" || source === "rights_changes";
    request<HistoryFact[]>(source, { offset }).then(data => {
      if (!Array.isArray(data) || data.length > 26 || !data.every(row =>
        typeof row.id === "string" && row.id.length > 0 && timestamp(row.at_secs) &&
        (source !== "connections" || (typeof row.project === "string" && row.project.length > 0)) &&
        (!staff || (typeof row.actor === "string" && typeof row.seq === "number" && Number.isSafeInteger(row.seq) &&
          row.seq > 0 && typeof row.action === "string" && Object.hasOwn(actions, row.action) &&
          (source === "appointments") === (row.action === "grant"))))) throw Error();
      if (current) set(data);
    }).catch(e => { if (current) fail(message(e)); });
    return () => { current = false; };
  }, [source, offset, revision]);
  const visible = rows?.slice(0,25).filter(row => include(row.at_secs, row.id, row.project, row.actor));
  return <section className="ft-command" style={{ overflowWrap: "anywhere" }}>
    {error ? <p role="alert">{t(error)}</p> : !rows ? <p role="status">{t("Загружаем…")}</p>
      : !visible?.length && <p>{t("Событий по запросу нет.")}</p>}
    <div className="r6-list s6-list">{visible?.map((row, index) => (
      <article className="at-box" key={index}>
        <strong>{row.action ? t(eventTitles[row.action]) : historySources[source][locale === "en" ? 1 : 0]}</strong>
        {row.actor && <p>{t("Автор —")} {readableSubject(row.actor)}</p>}
        <details><summary>{row.project && row.project + " / "}{readableSubject(row.id)} · <DateLabel seconds={row.at_secs} /></summary>
        {source === "registrations" && !/^subj-tg-[1-9][0-9]{0,19}$/.test(row.id) &&
          <p>{locale === "ru" ? "Карточка пользователя недоступна" : "User card unavailable"}</p>}
        {row.seq && <p>{t("Номер события —")} {row.seq}</p>}
        {source === "registrations" && <Related audit target={{ kind: "user", id: row.id, label: "Карточка пользователя" }} />}
        {source === "project_creations" && <Related audit target={{ kind: "project", id: row.id }} />}
        {source === "connections" && row.project && <Related audit target={{ kind: "resource", project: row.project, id: row.id }} />}
        {row.actor && <Related audit target={{ kind: "user", id: row.actor, label: "Открыть автора" }} />}
        {row.action && <button onClick={() => open(row.id)}>{t("Текущая карточка администратора")}</button>}
        </details>
      </article>
    ))}</div>
    {offset > 0 && <button onClick={() => move(offset - 25)}>{t("Предыдущая страница")}</button>}
    {rows?.length === 26 && <button onClick={() => move(offset + 25)}>{t("Следующая страница")}</button>}
    <button disabled={!rows && !error} onClick={() => {
      set(undefined); fail(undefined); refresh(v => v + 1);
    }}>{t("Обновить")}</button>
  </section>;
}

function AuditHistory({
  back,
  criteria,
  apply,
  reviewer,
  reviewed,
  events,
  registry,
  admins,
  more,
  busy,
  error,
  loadMore,
}: {
  back: React.ReactNode;
  criteria: AuditFilter;
  apply: (next: AuditFilter) => void;
  reviewer?: string;
  reviewed: (seq: number, actor: string) => void;
  events: Event[];
  registry: boolean;
  admins: Admin[];
  more: boolean;
  busy: boolean;
  error: TextKey | "";
  loadMore: () => void;
}) {
  const { t, locale } = usePlatformText();
  const [search, setSearch] = useState("");
  const [operation, filter] = useState("");
  const [target, open] = useState("");
  const [advanced, expand] = useState(false);
  const [draft, setDraft] = useState(criteria);
  const [detail, showDetail] = useState<number>();
  const [source, choose] = useState<HistorySource | "">("");
  const [local, updateLocal] = useState({ term: "", from: "", to: "" });
  const localFilter = (time: number, ...values: (string | null | undefined)[]) =>
    (!local.from || time * 1000 >= Date.parse(local.from + "T00:00:00Z")) &&
    (!local.to || time * 1000 < Date.parse(local.to + "T00:00:00Z") + 86400000) &&
    values.some(value => value?.toLowerCase().includes(local.term.trim().toLowerCase()));
  const [offset, move] = useState(0);
  const selector = <><div className="s2-head">{back}<R3Title title={locale === "ru" ? "Журнал действий" : "Activity log"}
    help={locale === "ru" ? "В истории назначений поиск идёт по всему журналу. В остальных разделах фильтруется текущая страница." : "Assignment history searches the full log. Other sections filter the current page."} /></div>{registry && <label className="at-box ft-command">
    {locale === "en" ? "History section" : "Раздел журнала"}
    <select value={source} onChange={e => { choose(e.target.value as HistorySource | ""); move(0); updateLocal({term:"",from:"",to:""}); }}>
      <option value="">{t("История действий")}</option>
      {Object.entries(historySources).map(([key, labels]) =>
        <option key={key} value={key}>{labels[locale === "en" ? 1 : 0]}</option>)}
    </select>
  </label>}</>;
  const filtered = Object.values(criteria).some(Boolean);
  // Retain version floors across card visits, never a cached permission snapshot.
  const versions = useRef(new Map<string, number>());
  const needle = search.trim().toLowerCase();
  const visible = events.filter(
    (e) =>
      (!operation || e.operation === operation) &&
      (!needle ||
        e.actor.toLowerCase().includes(needle) ||
        e.target.toLowerCase().includes(needle)),
  );
  const event = events.find((row) => row.seq === detail);
  if (event && !target) {
    return <EventCard registry={registry} event={event} back={() => showDetail(undefined)} backLabel="← К истории действий">
      {!event.reviewer && reviewer && reviewer !== event.actor && reviewer !== event.target &&
        <ReviewButton seq={event.seq} actor={reviewer} done={reviewed} />}
      {registry && <button disabled={busy} onClick={() => open(event.target)}>
        {t("Текущая карточка администратора")}
      </button>}
    </EventCard>;
  }
  if (registry && target) {
    const known = admins.find((a) => a.subject_id === target)?.version ?? 0;
    const minimum = events.reduce(
      (v, e) => (e.target === target ? Math.max(v, e.result.version) : v),
      known,
    );
    return (
      <CurrentAdmin
        subject={target}
        versions={versions.current}
        minimum={minimum}
        back={() => open("")}
      />
    );
  }
  if (registry && source) return <>{selector}
    <details className="s2-box">
      <summary>{locale === "ru" ? "Фильтры текущей страницы · UTC" : "Filter current page · UTC"} · {Object.values(local).filter(Boolean).length}</summary>
      <label>{locale === "ru" ? "Субъект или объект" : "Actor or object"}
        <input type="search" value={local.term} maxLength={128} onChange={e => updateLocal({...local,term:e.target.value})} />
      </label>
      <label>{locale === "ru" ? "С" : "From"}
        <input type="date" max={local.to} value={local.from} onChange={e => updateLocal({...local,from:e.target.value})} />
      </label>
      <label>{locale === "ru" ? "По" : "Through"}
        <input type="date" min={local.from} value={local.to} onChange={e => updateLocal({...local,to:e.target.value})} />
      </label>
      <button onClick={() => updateLocal({term:"",from:"",to:""})}>{locale === "ru" ? "Сбросить" : "Clear"}</button>
    </details>
    {Object.hasOwn(activitySources, source)
      ? <ActivityHistory include={localFilter} key={source + offset} source={source as ActivitySource} offset={offset} move={move} />
      : <ObjectHistory include={localFilter} key={source + offset} source={source} offset={offset} move={move} open={open} />}
  </>;
  return (
    <>
      {selector}
      <div className="s2-line">
        <small>{criteria.from || criteria.through ? [criteria.from || "…",criteria.through || "…"].join(" – ") + " UTC" :
          locale === "ru" ? "За всё время" : "All time"}</small>
        <Filters expanded={advanced} toggle={() => expand(!advanced)}
          count={[...Object.values(criteria), search, operation].filter(Boolean).length} />
        {(filtered || search || operation || advanced) && <button disabled={busy} onClick={() => {
          setDraft(allEvents); setSearch(""); filter(""); expand(false); if (filtered) apply(allEvents);
        }}>{locale === "ru" ? "Сбросить" : "Reset"}</button>}
      </div>
      {advanced && <>
      <form className="at-box ft-command" onSubmit={(event) => {
        event.preventDefault();
        expand(false);
        apply({ ...draft, actor: draft.actor.trim(), recipient: draft.recipient.trim() });
      }}>
        <h3>{t("Поиск по всей истории")}</h3>
        <label>{t("С даты (UTC)")}
          <input type="date" min="1970-01-01" max={draft.through || "9999-12-31"}
            value={draft.from} onChange={(e) => setDraft({ ...draft, from: e.target.value })} />
        </label>
        <label>{t("По дату включительно (UTC)")}
          <input type="date" min={draft.from || "1970-01-01"} max="9999-12-31"
            value={draft.through} onChange={(e) => setDraft({ ...draft, through: e.target.value })} />
        </label>
        <label>{t("Автор (точный идентификатор)")}
          <input maxLength={128} value={draft.actor}
            onChange={(e) => setDraft({ ...draft, actor: e.target.value })} />
        </label>
        <label>{t("Получатель (точный идентификатор)")}
          <input maxLength={128} value={draft.recipient}
            onChange={(e) => setDraft({ ...draft, recipient: e.target.value })} />
        </label>
        <button disabled={busy} type="submit">{t("Применить фильтры")}</button>
      </form>
      {!!events.length && (
        <section className="at-box ft-command">
          <h3>{t("По загруженным записям")}</h3>
          <label>
            {t("Автор или получатель")}
            <input
              type="search"
              maxLength={128}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder={t("Часть идентификатора")}
            />
          </label>
          <label>
            {t("Тип действия")}
            <select value={operation} onChange={(e) => filter(e.target.value)}>
              <option value="">{t("Все действия")}</option>
              {Object.entries(eventTitles).map(([op, title]) => (
                <option key={op} value={op}>
                  {t(title)}
                </option>
              ))}
            </select>
          </label>
          <small role="status">
            {locale === "en"
              ? `Matches: ${visible.length} of ${events.length} loaded entries.`
              : `Среди загруженных записей найдено ${visible.length} из ${events.length}.`}

          </small>
        </section>
      )}
      </>}
      {!events.length && <p>{filtered ? t("Событий по запросу нет.") : t("Действий пока нет.")}</p>}
      {events.length > 0 && !visible.length && <p>{t("Событий по запросу нет.")}</p>}
      <div className="r6-list s6-list">{visible.map((e) => (
        <button key={e.seq} className="s2-event" disabled={busy} onClick={() => showDetail(e.seq)}>
          <strong>{t(eventTitles[e.operation])}</strong>
          <time dateTime={e.occurred_at}>{new Date(e.occurred_at).toLocaleString(locale, {
            month:"short",day:"numeric",hour:"2-digit",minute:"2-digit"
          })}</time>
          <small>{readableSubject(e.actor)} → {readableSubject(e.target)}</small>
          <span aria-hidden="true">›</span>
        </button>
      ))}</div>
      {error && <p role="alert">{error && t(error)}</p>}
      {more && (
        <button disabled={busy} onClick={loadMore}>
          {busy ? t("Загружаем…") : t("Показать более ранние")}
        </button>
      )}
    </>
  );
}

function CurrentAdmin({
  subject,
  minimum,
  versions,
  back,
}: {
  subject: string;
  minimum: number;
  versions: Map<string, number>;
  back: () => void;
}) {
  const { t } = usePlatformText();
  const [revision, reload] = useState(0);
  const [row, set] = useState<Admin | null>();
  const [error, fail] = useState<TextKey | "">("");
  useEffect(() => {
    let current = true;
    request<{ admins: Admin[] }>("list")
      .then((result) => {
        if (!Array.isArray(result.admins) || !result.admins.every(validAdmin))
          throw Error();
        if (!current) return;
        const matches = result.admins.filter((a) => a.subject_id === subject);
        if (
          matches.length > 1 ||
          (matches.length &&
            matches[0].version < Math.max(minimum, versions.get(subject) ?? 0))
        )
          throw Error();
        if (matches[0]) versions.set(subject, matches[0].version);
        set(matches[0] ?? null);
      })
      .catch(() => {
        if (current)
          fail("Не удалось подтвердить текущие права. Обновите карточку.");
      });
    return () => {
      current = false;
    };
  }, [revision, subject, minimum, versions]);
  return (
    <>
      <div className="s2-head">
        <button data-r4-back className="r4-back r7-back" aria-label={t("Назад")} onClick={back}><span aria-label={t("Назад")}>‹</span></button>
        <h2>{t("Текущая карточка администратора")}</h2>
      </div>
      <section className="at-box">
        <strong>{readableSubject(subject)}</strong>
        {error ? (
          <p role="alert">{error && t(error)}</p>
        ) : row === undefined ? (
          <p role="status">{t("Проверяем реестр…")}</p>
        ) : row === null ? (
          <p>{t("Записи в реестре больше нет.")}</p>
        ) : (
          <p>{t("Текущий доступ —")} {accessSummary(row, t)}</p>
        )}
        <button
          disabled={row === undefined && !error}
          onClick={() => {
            set(undefined);
            fail("");
            reload((n) => n + 1);
          }}
        >
          {t("Обновить карточку")}
        </button>
      </section>
    </>
  );
}
