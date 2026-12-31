import { PlatformNotifications, type NoticeLink } from "./PlatformNotifications";
import { R3Row, R3Title } from "./R3";
import { useEffect, useRef, useState } from "react";
import { callContract, newRequestId } from "../api/client";

type Presentation = {
  name: string; description: string; greeting: string; launch_label: string; default_locale: string;
};
type Access = {
  registration_open: boolean; closed_testing: boolean; allowed_ids: string[];
  maintenance: boolean; maintenance_message: string;
};
type Snapshot = {
  notification_sources?: string[];
  subject_id: string; can_edit: boolean; settings: { version: number; presentation: Presentation; access?: Access; defaults?: Defaults; catalog?: Tier[]; ceiling?: Ceiling };
};
const fields = [
  ["name", "Название платформы", "Platform name", 64],
  ["description", "Описание", "Description", 512],
  ["greeting", "Приветствие", "Greeting", 1024],
  ["launch_label", "Текст кнопки запуска", "Launch button text", 64],
] as const;
const plain = (s: string, max: number) => typeof s === "string" && s === s.trim() &&
  s.length <= max && !/[<>\u202a-\u202e\u2066-\u2069]/u.test(s) &&
  Array.from(s).every(ch => (max > 64 && ch === "\n") ||
    (ch.charCodeAt(0) >= 32 && (ch.charCodeAt(0) < 127 || ch.charCodeAt(0) > 159)));
function valid(p: Presentation) {
  return p && ["ru", "en"].includes(p.default_locale) &&
    fields.every(([key,,,max]) => plain(p[key], max) && (key === "description" || !!p[key]));
}
function same(a: Presentation, b: Presentation) {
  return a.default_locale === b.default_locale && fields.every(([key]) => a[key] === b[key]);
}

function validIds(ids: string[]) {
  return Array.isArray(ids) && ids.length <= 100 && new Set(ids).size === ids.length &&
    ids.every(id => typeof id === "string" && /^[1-9][0-9]{0,19}$/.test(id) &&
      (id.length < 20 || id <= "18446744073709551615"));
}
function validAccess(a: Access) {
  return !!a && [a.registration_open, a.closed_testing, a.maintenance].every(v => typeof v === "boolean") &&
    validIds(a.allowed_ids) && plain(a.maintenance_message, 512) &&
    (!a.maintenance || a.maintenance_message.length > 0);
}
function sameAccess(a: Access, b: Access) {
  return a.registration_open === b.registration_open && a.closed_testing === b.closed_testing &&
    a.maintenance === b.maintenance && a.maintenance_message === b.maintenance_message &&
    a.allowed_ids.join("\n") === b.allowed_ids.join("\n");
}

const flags = [
  ["rules_enabled", "Правила", "Rules"],
  ["spaces_enabled", "Пользовательские пространства", "Custom spaces"],
  ["exports_enabled", "Экспорт", "Exports"],
  ["notify_tickets", "Новые обращения", "New tickets"],
  ["notify_failures", "Ошибки операций", "Operation failures"],
] as const;
const quotas = [
  ["max_projects", "Проекты на владельца", "Projects per owner"],
  ["max_rules", "Правила", "Rules"], ["max_resources", "Ресурсы", "Resources"],
  ["max_exports_per_day", "Экспорты за день", "Exports per day"],
] as const;
type Ceiling = Record<typeof quotas[number][0], number>;
const tiers = ["FREE","PRO","ENTERPRISE"] as const;
type Tier = {tier: typeof tiers[number]; base: Omit<Ceiling,"max_projects">; effective: Omit<Ceiling,"max_projects">};
type Caps = Partial<Record<keyof Tier["base"], number | null>>;
type Defaults = Record<typeof flags[number][0], boolean> & Record<keyof Ceiling, number | null> & {
  tier_caps?: Partial<Record<Tier["tier"], Caps>>;
  telegram_group?: string; telegram_topic?: string;
  timezone_minutes: number; support_email: string; support_handle: string;
};
const offsets = Array.from({length: 105}, (_, i) => i * 15 - 720);
function zone(n: number) {
  const pad = (x: number) => String(x).padStart(2, "0");
  return "UTC" + (n < 0 ? "-" : "+") + pad(Math.floor(Math.abs(n) / 60)) + ":" + pad(Math.abs(n) % 60);
}
function emailValid(value: string) {
  if (!value) return true;
  const [local, domain, extra] = value.split("@");
  return value.length <= 254 && extra === undefined && !!domain && !!local &&
    /^[A-Za-z0-9._+-]{1,64}$/.test(local) && !local.includes("..") && !local.startsWith(".") &&
    !local.endsWith(".") && domain.includes(".") && domain.split(".").every(label =>
      /^[A-Za-z0-9-]{1,63}$/.test(label) && !label.startsWith("-") && !label.endsWith("-"));
}
function validDefaults(d: Defaults, cap?: Ceiling) {
  const group = d?.telegram_group ?? "";
  const topic = d?.telegram_topic ?? "";
  return (!group ? !topic : /^-[1-9][0-9]{0,15}$/.test(group) && Number(group) > -(2**52) &&
    (!topic || (/^[1-9][0-9]{0,9}$/.test(topic) && Number(topic) <= 2147483647))) &&
    !!d && !!cap && offsets.includes(d.timezone_minutes) &&
    typeof d.support_email === "string" && emailValid(d.support_email) &&
    typeof d.support_handle === "string" && (!d.support_handle || /^@[a-zA-Z][a-zA-Z0-9_]{4,31}$/.test(d.support_handle)) &&
    flags.every(([key]) => typeof d[key] === "boolean") &&
    quotas.every(([key]) => {
      const n = d[key];
      return Number.isSafeInteger(cap[key]) && cap[key] > 0 &&
        (n === null || (Number.isSafeInteger(n) && n >= 1 && n <= cap[key]));
    });
}
function sameDefaults(a: Defaults, b: Defaults) {
  return a.telegram_group === b.telegram_group && a.telegram_topic === b.telegram_topic &&
    tiers.every(tier => quotas.every(([key]) => key === "max_projects" ||
      (a.tier_caps?.[tier]?.[key] ?? null) === (b.tier_caps?.[tier]?.[key] ?? null))) &&
    a.timezone_minutes === b.timezone_minutes && a.support_email === b.support_email &&
    a.support_handle === b.support_handle && [...flags, ...quotas].every(([key]) => a[key] === b[key]);
}
type Panel = "catalog" | "access" | "notifications" | "info" | "modules" | "limits";
function DefaultFields({ d, cap, ru, disabled, change, panel }: {
  panel: Panel;
  d: Defaults; cap: Ceiling; ru: boolean; disabled: boolean; change: (next: Defaults) => void;
}) {
  const style = { minWidth: 0, width: "100%", boxSizing: "border-box" as const };
  const hints: Record<string,string> = {
    rules_enabled: ru
      ? "Для действующих проектов выключение устанавливает лимит правил 0. Включение возвращает ограничения тарифа и платформы."
      : "Turning this off sets the rule limit to zero for active projects. Turning it on restores plan and platform limits.",
    spaces_enabled: ru
      ? "Пользовательские пространства доступны проектам, чей тариф их разрешает. Выключение ограничивает и действующие проекты."
      : "Custom spaces require a supporting plan. Turning this off also restricts existing projects.",
    exports_enabled: ru
      ? "Пользователи с правом экспорта могут запрашивать выгрузку своих данных в пределах квоты проекта. Выключение обнуляет суточную квоту действующих проектов."
      : "Users with export permission can request their data within the project quota. Turning this off sets the daily quota to zero for existing projects.",
    notify_tickets: ru
      ? "Показывать доступные обращения в ленте администраторов приложения."
      : "Show accessible tickets in the in-app admin feed.",
    notify_failures: ru
      ? "Показывать доступные ошибки операций в ленте администраторов приложения."
      : "Show accessible operation failures in the in-app admin feed.",
  };
  const toggles = (from: number, to: number) => flags.slice(from, to).map(([key, label, en]) =>
    <div key={key} className="stack-xs"><label><input type="checkbox" checked={d[key]}
      onChange={e => change({...d, [key]:e.target.checked})} /> {ru ? label : en}</label>
      <small className="r6-meta">{hints[key]}</small></div>);
  return <fieldset className="ft-command" style={{minWidth:0}} disabled={disabled}>
    <legend>{panel === "notifications" ? (ru ? "Лента в приложении" : "In-app feed")
      : (ru ? "Настройки по умолчанию" : "Platform defaults")}</legend>
    {panel === "info" && <>
    <label>{ru ? "Часовой пояс" : "Time zone"}
      <select value={d.timezone_minutes} onChange={e => change({...d, timezone_minutes:Number(e.target.value)})}>
        {offsets.map(n => <option key={n} value={n}>{zone(n)}</option>)}
      </select>
    </label>
    <h3>{ru ? "Контакты поддержки" : "Support contacts"}</h3>
    <label>{ru ? "Электронная почта" : "Email"}
      <input style={style} type="email" maxLength={254} value={d.support_email}
        onChange={e => change({...d, support_email:e.target.value})} />
      {!emailValid(d.support_email) && <small role="alert">{ru ? "Проверьте адрес почты" : "Check the email address"}</small>}
    </label>
    <label>Telegram @username
      <input style={style} maxLength={33} value={d.support_handle}
        onChange={e => change({...d, support_handle:e.target.value})} />
      {d.support_handle && !/^@[a-zA-Z][a-zA-Z0-9_]{4,31}$/.test(d.support_handle) &&
        <small role="alert">{ru ? "Укажите @ и 5–32 символа, начиная с буквы" : "Use @ and 5–32 characters starting with a letter"}</small>}
    </label>
    </>}
    {panel === "modules" && <>
    {toggles(0,3)}</>}
    {panel === "notifications" && <>
    {toggles(3,5)}
    {d.telegram_group !== undefined && <>
      <h3>{ru ? "Копии в Telegram" : "Telegram copies"}</h3>
      <label>{ru ? "ID группы" : "Group ID"}
        <input style={style} value={d.telegram_group} maxLength={17}
          onChange={e=>change({...d,telegram_group:e.target.value})} /></label>
      <label>{ru ? "ID темы (необязательно)" : "Topic ID (optional)"}
        <input style={style} inputMode="numeric" value={d.telegram_topic ?? ""} maxLength={10}
          onChange={e=>change({...d,telegram_topic:e.target.value})} /></label>
      <small>{ru ? "Укажите отрицательный ID группы и положительный номер темы. Очистите оба поля для удаления адресата. В тестовом режиме сохраняется только адрес, отправка отключена."
        : "Use a negative group ID and a positive topic number. Clear both to remove. Test mode stores the destination only, delivery is off."}</small>
    </>}
    </>}
    {panel === "limits" && <>
    <h3>{ru ? "Ограничения по умолчанию" : "Default limits"}</h3>
    <p>{ru ? "Общие лимиты применяются и к действующим проектам. Пустое поле сохраняет лимит тарифа. Действует меньшее из двух значений."
      : "Platform limits also apply to existing projects. Leave blank to inherit the plan limit. The lower limit applies."}</p>
    {quotas.map(([key,label,en]) => <label key={key}>{ru ? label : en} (1–{cap[key]})
      <input type="number" style={style} min={1} step={1} max={cap[key]} value={d[key] ?? ""}
        placeholder={ru ? "По тарифу" : "Plan limit"}
        onChange={e => change({...d, [key]:e.target.value === "" ? null : Number(e.target.value)})} />
      {d[key] !== null && (!Number.isSafeInteger(d[key]) || d[key]! < 1 || d[key]! > cap[key]) &&
        <small role="alert">{ru ? "Введите целое число" : "Enter a whole number"} · 1–{cap[key]}</small>}
    </label>)}</>}
    {!validDefaults(d,cap) && <p role="alert">{ru ? "Проверьте формат контактов и диапазоны лимитов."
      : "Check the contact details and quota ranges."}</p>}
  </fieldset>;
}

export function PlatformSettings({ initialPanel, subject, owner, locale, plans, related, back }: {
  initialPanel?: "limits" | "catalog";
  back?: () => void;
  related?: NoticeLink;
  plans?: () => void;
  subject: string; owner: boolean; locale: "ru" | "en";
}) {
  const ru = locale === "ru";
  const [panel, pick] = useState<Panel | undefined>(initialPanel);
  const [snapshot, set] = useState<Snapshot>();
  const [draft, edit] = useState<Presentation>();
  const [defaults, setDefaults] = useState<Defaults>();
  const [access, setAccess] = useState<Access>();
  const [block, chooseBlock] = useState<"registration"|"testing"|"maintenance">("registration");
  const [confirmed, confirm] = useState(false);
  const [busy, wait] = useState(false);
  const [error, fail] = useState("");
  const [saved, notify] = useState(false);
  const [refreshed, markFresh] = useState(false);
  const pending = useRef(false);
  const editable = owner && snapshot?.can_edit === true;
  const accessChanged = !!(access && snapshot?.settings.access && !sameAccess(access, snapshot.settings.access));
  const accessReady = !accessChanged || (!!access && validAccess(access) && confirmed);
  function changeAccess(next: Access) {
    setAccess(next);
    confirm(false);
    notify(false);
  }
  const defaultsChanged = !!(defaults && snapshot?.settings.defaults && !sameDefaults(defaults, snapshot.settings.defaults));
  const defaultsReady = !defaultsChanged || (!!defaults && validDefaults(defaults, snapshot?.settings.ceiling));
  const dirty = defaultsChanged || accessChanged || !!(draft && snapshot && !same(draft, snapshot.settings.presentation));
  const change = (p: Presentation) => { edit(p); notify(false); };
  async function load(save = false) {
    if (pending.current || (save && (!editable || !accessReady || !defaultsReady || !draft || !dirty || !valid(draft)))) return;
    pending.current = true;
    markFresh(false);
    wait(true);
    fail("");
    notify(false);
    try {
      const version = snapshot?.settings.version;
      const { result } = await callContract<Snapshot>("FT.platform.admin.v1", {
        request_id: newRequestId("platform-settings"),
        ...(save ? { operation: "settings_update", expected_version: version, input: draft, ...(accessChanged && { access }), ...(defaultsChanged && { defaults }) }
          : { operation: "settings_read" }),
      }, { mutation: true });
      if (result.subject_id !== subject || typeof result.can_edit !== "boolean" ||
          !Number.isSafeInteger(result.settings.version) || result.settings.version < 1 ||
          (result.settings.defaults !== undefined && !validDefaults(result.settings.defaults, result.settings.ceiling)) ||
          (save && defaultsChanged && (!result.settings.defaults || !defaults || !sameDefaults(defaults, result.settings.defaults))) ||
          (result.settings.access !== undefined && (!owner || !result.can_edit || !validAccess(result.settings.access))) ||
          (save && accessChanged && (!result.settings.access || !access || !sameAccess(access, result.settings.access))) ||
          !valid(result.settings.presentation) || (save && (!version || !draft || !result.can_edit ||
            result.settings.version !== version + 1 || !same(result.settings.presentation, draft)))) throw Error();
      if ((panel === "access" && !result.settings.access) ||
        (panel && panel !== "info" && panel !== "access" && (!result.settings.defaults || !result.settings.ceiling)))
        pick(undefined);
      // On a manual refresh reapply only edited fields, never stale unrelated settings.
      function merge<T extends object>(fresh: T, old?: T, local?: T): T {
        if (save || !result.can_edit || !old || !local) return fresh;
        const updated = {...fresh};
        for (const field of Object.keys(fresh) as (keyof T)[]) {
          if (JSON.stringify(old[field]) !== JSON.stringify(local[field])) updated[field] = local[field];
        }
        return updated;
      }
      const fresh = result.settings;
      const nextDefaults = fresh.defaults && merge(fresh.defaults, snapshot?.settings.defaults, defaults);
      if (nextDefaults && !save && result.can_edit && snapshot?.settings.defaults && defaults) {
        const prior = snapshot.settings.defaults;
        const caps = {...fresh.defaults?.tier_caps};
        for (const tier of tiers) for (const [key] of quotas) {
          if (key === "max_projects") continue;
          const local = defaults.tier_caps?.[tier]?.[key] ?? null;
          if (local !== (prior.tier_caps?.[tier]?.[key] ?? null))
            caps[tier] = {...caps[tier], [key]:local};
        }
        nextDefaults.tier_caps = caps;
      }
      setDefaults(nextDefaults);
      setAccess(fresh.access && merge(fresh.access, snapshot?.settings.access, access));
      confirm(false);
      set(result);
      edit(merge(fresh.presentation, snapshot?.settings.presentation, draft));
      notify(save);
      markFresh(!save && !!panel);
    } catch (e) {
      const status = (e as { httpStatus?: number })?.httpStatus;
      confirm(false);
      if (status === 401 || status === 403) {
        set(undefined);
        pick(undefined);
        setDefaults(undefined); setAccess(undefined);
        edit(undefined);
      }
      fail(status === 409
        ? (ru ? "Настройки уже изменились. Загрузите актуальную версию." : "Settings changed. Reload the latest version.")
        : status === 403 ? (ru ? "Нет доступа к настройкам." : "Settings access denied.")
        : (ru ? "Не удалось подтвердить настройки. Обновите данные." : "Unable to verify settings. Reload data."));
    } finally {
      pending.current = false;
      wait(false);
    }
  }
  useEffect(() => { void load(); }, []);
  const options: [Panel, string, string, string][] = [
    ["access", "shield", ru ? "Доступ" : "Access", ru ? "Регистрация, допуск и обслуживание" : "Registration, allowlist and maintenance"],
    ["notifications", "bell", ru ? "Уведомления" : "Notifications", ru ? "Обращения и ошибки" : "Tickets and failures"],
    ["info", "home", ru ? "Основная информация" : "Basic information", ru ? "Запуск, язык, время и контакты" : "Launch, language, time and contacts"],
    ["modules", "box", ru ? "Модули" : "Modules", ru ? "Доступные функции" : "Feature availability"],
    ["limits", "graph", ru ? "Лимиты" : "Limits", ru ? "Ограничения по умолчанию" : "Platform defaults"],
    ["catalog", "graph", ru ? "Каталог тарифов" : "Plan catalog", ru ? "Лимиты тарифов тестовых проектов" : "Test project plan limits"],
  ];
  const menu = options.map(([id, icon, title, detail]) => {
    if (!snapshot || (id === "catalog" && !snapshot.settings.catalog?.length)) return null;
    if (id === "access" ? !editable || !access : id !== "info" && (!defaults || !snapshot?.settings.ceiling)) return null;
    return <R3Row key={id} icon={icon} title={title} detail={detail} disabled={busy || dirty}
      onClick={() => { pick(panel === id ? undefined : id); notify(false); }} />;
  });
  function yes(value: boolean) {
    return value ? (ru ? "Включено" : "Enabled") : (ru ? "Выключено" : "Disabled");
  }
  const before = snapshot?.settings.access;
  const changes: string[] = [];
  function diff(label:string, from:string, to:string) {
    if (from !== to) changes.push(label + " · " + (from || "—") + " → " + (to || "—"));
  }
  if (access && before && accessChanged) {
    diff(ru ? "Регистрация" : "Registration",yes(before.registration_open),yes(access.registration_open));
    diff(ru ? "Закрытый тест" : "Closed testing",yes(before.closed_testing),yes(access.closed_testing));
    diff(ru ? "Допуск" : "Allowlist",before.allowed_ids.join(", "),access.allowed_ids.join(", "));
    diff(ru ? "Обслуживание" : "Maintenance",yes(before.maintenance),yes(access.maintenance));
    diff(ru ? "Сообщение" : "Message",before.maintenance_message,access.maintenance_message);
  }
  const prior = snapshot?.settings.defaults;
  if (defaults && prior && defaultsChanged) {
    for (const [key,label,en] of flags) diff(ru ? label : en,yes(prior[key]),yes(defaults[key]));
    const inherited = ru ? "По тарифу" : "Plan limit";
    for (const [key,label,en] of quotas) diff(ru ? label : en,String(prior[key] ?? inherited),String(defaults[key] ?? inherited));
    diff(ru ? "Часовой пояс" : "Time zone",zone(prior.timezone_minutes),zone(defaults.timezone_minutes));
    diff("Email",prior.support_email,defaults.support_email);
    diff("Telegram",prior.support_handle,defaults.support_handle);
    diff(ru?"Группа":"Group", prior.telegram_group || "—", defaults.telegram_group || "—");
    diff(ru?"Тема":"Topic", prior.telegram_topic || "—", defaults.telegram_topic || "—");
    for (const tier of tiers) for (const [key,label,en] of quotas) if (key !== "max_projects")
      diff(tier+" · "+(ru?label:en),String(prior.tier_caps?.[tier]?.[key] ?? inherited),String(defaults.tier_caps?.[tier]?.[key] ?? inherited));
  }
  if (draft && snapshot) {
    for (const [key,label,en] of fields) diff(ru ? label : en,snapshot.settings.presentation[key],draft[key]);
    diff(ru ? "Язык" : "Language",snapshot.settings.presentation.default_locale,draft.default_locale);
  }
  const current = options.find(([id]) => id === panel);
  return <section className="r4-section" data-r4-level={panel ?? "settings"} data-testid="platform-settings">
      <div className="s2-head">
      {(panel || back) && <button data-r4-back className="r4-back r7-back" aria-label={ru ? "Назад" : "Back"} type="button" disabled={busy || dirty}
        onClick={() => { if (panel && !initialPanel) { pick(undefined); notify(false); markFresh(false); } else back?.(); }}>
        ‹
      </button>}
      <R3Title title={current?.[2] ?? (ru ? "Настройки платформы" : "Platform settings")}
        help={current?.[3] ?? (ru ? "Настройки действуют на всю платформу. Изменения доступны владельцу."
          : "Platform-wide settings. Only the owner can edit them.")} />
      </div>
      {dirty && <small>{ru ? "Перед выходом сохраните или отмените изменения." : "Save or discard changes before leaving."}</small>}
      {!panel && <>
        {snapshot && <p className="r6-meta">{editable
          ? (ru ? "Настройки всей платформы · Редактирование" : "Platform-wide · Editing enabled")
          : (ru ? "Настройки всей платформы · Только просмотр" : "Platform-wide · Read only")}</p>}
        {snapshot && <div className="s2-links r6-list">{menu[2]}{menu[0]}{menu[1]}</div>}
        {(plans || menu[3] || menu[4]) && <>
          <h2>{ru ? "Возможности и ограничения" : "Features and limits"}</h2>
          <div className="s2-links r6-list">
            {menu[5]}
            {plans && <R3Row icon="graph" title={ru ? "Тарифы проектов" : "Project plans"}
              detail={ru ? "Сравнение и расход по проектам" : "Compare plans and project usage"}
              disabled={busy || dirty} onClick={plans} />}
            {menu[3]}{menu[4]}
          </div>
        </>}
      </>}
      {busy && <p role="status">{ru ? "Проверяем настройки…" : "Checking settings…"}</p>}
      {error && <p role="alert">{error}</p>}
      {panel && draft && snapshot && <form className="ft-command r6-stack s6-settings" onSubmit={e => { e.preventDefault(); void load(true); }}>

        {editable ? <small>{ru
          ? "Вы можете менять настройки платформы. Изменения вступят в силу после сохранения."
          : "You can edit platform settings. Changes take effect after saving."}</small>
          : <p>{owner
            ? (ru ? "Только просмотр. Сервер не разрешил запись. Проверьте доступ владельца и загрузите данные заново."
              : "Read only. The server did not grant write access. Check owner permissions and reload.")
            : (ru ? "Только просмотр. Для изменения обратитесь к владельцу платформы."
              : "Read only. Contact the platform owner to make changes.")}</p>}
        {panel === "notifications" && <small>{ru ? "Эти параметры относятся только к ленте в приложении. История действий сохраняется."
          : "These settings apply only to the in-app feed. Action history remains available."}</small>}
        {panel === "info" && <>
        {editable ? <>
        <small>{ru ? "Все поля запуска, кроме описания, обязательны." : "All launch fields except the description are required."}</small>
        {fields.map(([key, label, english, max]) => {
          const props = {
            value: draft[key], disabled: busy || !editable, maxLength: max, required: key !== "description",
            style: { width: "100%", minWidth: 0, boxSizing: "border-box" as const },
            onChange: (e: React.ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) =>
              change({ ...draft, [key]: e.target.value }),
          };
          return <label key={key}>{ru ? label : english}
            {max > 64 ? <textarea rows={3} {...props} /> : <input type="text" {...props} />}
            {(!plain(draft[key],max) || (key !== "description" && !draft[key])) &&
              <small role="alert">{ru ? "Введите обычный текст без разметки и пробелов по краям." : "Use plain text without leading or trailing spaces."}</small>}
          </label>;
        })}
        <label>{ru ? "Язык по умолчанию" : "Default language"}
          <select disabled={busy || !editable} value={draft.default_locale}
            onChange={e => change({ ...draft, default_locale: e.target.value })}>
            <option value="ru">Русский</option><option value="en">English</option>
          </select>
        </label>
        </> : <dl className="s2-values">
          {fields.map(([key,label,en]) => <div key={key}><dt>{ru ? label : en}</dt>
            <dd>{draft[key] || (ru ? "Не указано" : "Not specified")}</dd></div>)}
          <div><dt>{ru ? "Язык по умолчанию" : "Default language"}</dt>
            <dd>{draft.default_locale === "ru" ? "Русский" : "English"}</dd></div>
          {defaults && <>
            <div><dt>{ru ? "Часовой пояс" : "Time zone"}</dt><dd>{zone(defaults.timezone_minutes)}</dd></div>
            <div><dt>{ru ? "Почта поддержки" : "Support email"}</dt><dd>{defaults.support_email || (ru ? "Не указан" : "Not specified")}</dd></div>
            <div><dt>Telegram</dt><dd>{defaults.support_handle || (ru ? "Не указан" : "Not specified")}</dd></div>
          </>}
        </dl>}
        {!defaults && <small>{ru ? "Контакты и часовой пояс недоступны" : "Contacts and time zone unavailable"}</small>}
        <details className="s6-preview" data-testid="launch-preview">
          <summary>{ru ? "Предпросмотр запуска" : "Launch preview"}</summary>
          <strong>{draft.name}</strong>
          <p>{draft.description}</p><p>{draft.greeting}</p>
          <span className="s2-badge">{draft.launch_label}</span>
        </details>
        </>}
        {!editable && panel === "limits" && defaults && <dl className="s2-values">
          {quotas.map(([key,label,en]) => <div key={key}><dt>{ru ? label : en}</dt>
            <dd>{defaults[key] ?? (ru ? "По тарифу" : "Plan limit")}</dd></div>)}
        </dl>}
        {!editable && (panel === "notifications" || panel === "modules") && defaults && <dl className="s2-values">
          {(panel === "modules" ? flags.slice(0,3) : flags.slice(3,5)).map(([key,label,en]) => <div key={key}>
            <dt>{ru ? label : en}</dt><dd>{yes(defaults[key])}</dd></div>)}
        </dl>}
        {panel === "catalog" && !snapshot.settings.catalog?.length && <p role="alert">{ru?"Каталог недоступен":"Catalog unavailable"}</p>}
        {panel === "catalog" && defaults && <>
          <p>{ru ? "Для тестовых проектов можно уменьшить лимиты. Очистите поле, чтобы вернуть базовое значение. Указан действующий предел с учётом общих ограничений."
            : "Lower limits for test projects or clear a field to inherit. Effective limits include global restrictions."}</p>
          {snapshot.settings.catalog?.map(({tier,base,effective}) =>
            <fieldset key={tier} disabled={!editable || busy} style={{minWidth:0}}>
              <legend>{tier}</legend>
              {quotas.map(([key,label,en]) => key === "max_projects" ? null :
                <label key={key}>{ru?label:en} · {ru?"действует":"effective"} {effective[key]} / {base[key]}
                  <input type="number" min={1} max={base[key]} step={1} placeholder={String(base[key])}
                    value={defaults.tier_caps?.[tier]?.[key] ?? ""}
                    onChange={e=>{
                      const cap={...defaults.tier_caps?.[tier],[key]:e.target.value===""?null:Number(e.target.value)};
                      setDefaults({...defaults,tier_caps:{...defaults.tier_caps,[tier]:cap}});
                      notify(false);
                    }}/>
                </label>)}
            </fieldset>)}
        </>}
        {panel !== "access" && panel !== "catalog" && editable &&
          defaults && snapshot.settings.ceiling && <DefaultFields panel={panel} d={defaults} cap={snapshot.settings.ceiling}
          ru={ru} disabled={busy || !editable} change={next => { setDefaults(next); notify(false); }} />}
        {panel === "access" && editable && access && <fieldset className="ft-command" disabled={busy} style={{ minWidth: 0 }}>
          <legend>{ru ? "Доступ к платформе" : "Platform access"}</legend>
          <div className="r4-tabs at-tabs" style={{
            display:"grid",gridTemplateColumns:"1fr 1fr minmax(126px,1.55fr)",
            alignItems:"stretch",gap:4,width:"100%",minHeight:52
          }}>
            {(["registration","testing","maintenance"] as const).map((id,i) =>
              <button key={id} type="button" disabled={dirty && block !== id} aria-pressed={block===id}
                style={{minWidth:0,minHeight:52,padding:"6px 3px",
                  whiteSpace:"normal",overflowWrap:"normal",lineHeight:1.2,fontSize:13}}
                onClick={() => { chooseBlock(id); notify(false); }}>
                {(ru ? ["Релиз","Пилот","Обслуживание"] : ["Release","Pilot","Maintenance"])[i]}
              </button>)}
          </div>
          <div className="at-box stack-sm" aria-live="polite">
            <strong>{ru ? "Условия входа" : "Sign-in conditions"}</strong>
            <small>{ru ? "Новые пользователи" : "New users"}</small>
            <div>{access.maintenance
              ? (ru ? "Регистрация приостановлена на время обслуживания."
                : "Registration is paused during maintenance.")
              : !access.registration_open
                ? (ru ? "Регистрация закрыта." : "Registration is closed.")
                : access.closed_testing
                  ? (ru ? "Регистрация только для участников списка допуска."
                    : "Only allowlisted users can register.")
                  : (ru ? "Регистрация открыта." : "Registration is open.")}</div>
            <small>{ru ? "Действующие пользователи" : "Existing users"}</small>
            <div>{access.maintenance
              ? (ru ? "Вход только для владельца." : "Owner access only.")
              : access.closed_testing
                ? (ru ? "Вход для владельца и пользователей из списка."
                  : "The owner and allowlisted users can sign in.")
                : (ru ? "Обычные условия входа." : "Standard sign-in conditions.")}</div>
            <small className="r6-meta">{ru
              ? "Владелец сохраняет доступ. Ограничения среды действуют отдельно. Право создавать проекты здесь не меняется."
              : "The owner retains access. Environment restrictions still apply. These settings do not grant project creation rights."}</small>
          </div>
          {block==="registration" && <>
          <label><input type="checkbox" checked={access.registration_open}
            onChange={e => changeAccess({ ...access, registration_open: e.target.checked })} />
            {ru ? "Разрешить регистрацию" : "Allow registration"}</label>
          {!access.registration_open && <p>{ru ? "Новые пользователи не смогут зарегистрироваться." : "New users cannot register."}</p>}
          {access.registration_open && <p>{ru ? "Новые пользователи смогут регистрироваться с учётом ограничений входа." : "New users may register subject to access restrictions."}</p>}
          </>}
          {block==="testing" && <>
          <label><input type="checkbox" checked={access.closed_testing}
            onChange={e => changeAccess({ ...access, closed_testing: e.target.checked })} />
            {ru ? "Закрытое тестирование" : "Closed testing"}</label>
          <p>{ru ? "В закрытом режиме вход доступен владельцу и указанным пользователям. Ограничения окружения сохраняются."
            : "Closed testing allows the owner and listed users only. Deployment restrictions still apply."}</p>
          <label>{ru ? "Допущенные Telegram ID, по одному в строке" : "Allowed Telegram IDs, one per line"}
            <textarea rows={4} maxLength={2100} style={{ width:"100%", boxSizing:"border-box" }}
              value={access.allowed_ids.join("\n")} onChange={e => changeAccess({ ...access,
                allowed_ids: e.target.value ? e.target.value.split("\n") : [] })}
              onBlur={() => changeAccess({ ...access, allowed_ids: access.allowed_ids.map(id => id.trim()).filter(Boolean) })} />
          </label>
          {!validIds(access.allowed_ids) && <p role="alert">{ru ? "Укажите до 100 разных положительных числовых ID без ведущих нулей."
            : "Use up to 100 unique positive IDs without leading zeros."}</p>}
          {access.closed_testing && !access.allowed_ids.length && <p>{ru ? "Войти сможет только владелец." : "Only the owner can sign in."}</p>}
          </>}
          {block==="maintenance" && <>
          <label><input type="checkbox" checked={access.maintenance}
            onChange={e => changeAccess({ ...access, maintenance: e.target.checked })} />
            {ru ? "Техническое обслуживание" : "Maintenance mode"}</label>
          <label>{ru ? "Сообщение о технических работах" : "Maintenance message"}
            <textarea rows={3} required={access.maintenance} maxLength={512}
              style={{ width:"100%", boxSizing:"border-box" }} value={access.maintenance_message}
              onChange={e => changeAccess({ ...access, maintenance_message:e.target.value })} />
          </label>
          {(!plain(access.maintenance_message,512) || (access.maintenance && !access.maintenance_message)) &&
            <p role="alert">{ru ? "Укажите сообщение без разметки и пробелов по краям." : "Enter a plain message without surrounding spaces."}</p>}
          {access.maintenance && <p style={{whiteSpace:"pre-wrap", overflowWrap:"anywhere"}}>
            {ru ? "Вход останется только у владельца. Сообщение для пользователей" : "Owner access only. User message"}
            {"\n"}{access.maintenance_message}
          </p>}
          {!access.maintenance && <p>{ru ? "Для входа снова действуют обычные условия допуска." : "Regular access conditions apply."}</p>}
          </>}
        </fieldset>}
        {dirty && <section className="s2-box" aria-live="polite">
          <strong>{ru ? "Было → станет" : "Before → after"}</strong>
          {changes.map(line => <p key={line}>{line}</p>)}
          {accessChanged && <label><input type="checkbox" checked={confirmed} onChange={e => confirm(e.target.checked)} />
            {ru ? "Подтверждаю изменение условий доступа" : "Confirm access changes"}</label>}
        </section>}
        {editable && !valid(draft) && <p role="alert">{ru
          ? "Заполните обязательные поля простым текстом без разметки и пробелов по краям."
          : "Complete required fields with plain text and remove leading or trailing spaces."}</p>}
        {dirty && <div className="r6-actions">
          {editable && <button className="r3-primary r6-primary" disabled={busy || !accessReady || !defaultsReady || !valid(draft)}>{ru ? "Сохранить изменения" : "Save changes"}</button>}
          <button disabled={busy} type="button" onClick={() => { change(snapshot.settings.presentation); setDefaults(snapshot.settings.defaults); setAccess(snapshot.settings.access); confirm(false); }}>
            {ru ? "Отменить изменения" : "Discard changes"}
          </button>
        </div>}
        {panel === "info" && <details className="s6-record">
          <summary>{ru ? "Сведения" : "Information"}</summary>
          <small className="r6-meta">{ru ? "Версия настроек" : "Settings version"} · {snapshot.settings.version}</small>
        </details>}
        {saved && <p role="status">{ru ? "Настройки сохранены" : "Settings saved"}</p>}
      </form>}
      {dirty && <small>{ru ? "При обновлении ваши правки останутся в форме. Сверьте их с текущими значениями." :
        "Refreshing keeps your edits. Compare them with the latest values."}</small>}
      {refreshed && panel && <p role="status">{dirty
        ? (ru ? "Данные загружены. Ваши изменения ещё не сохранены." : "Data reloaded. Your edits are still unsaved.")
        : (ru ? "Данные актуальны" : "Data is up to date")}</p>}
      {(panel || error) && <button className="r4-secondary" disabled={busy} type="button" onClick={() => void load()}>
        {ru ? "Загрузить заново" : "Reload"}
      </button>}
      {panel === "notifications" && <section className="s2-box">
        <h3>{ru ? "Получатели" : "Recipients"}</h3>
        <p>{ru
          ? "Обращения и ошибки операций видны в приложении администраторам с доступом к соответствующим событиям."
          : "Tickets and operation failures appear in the app for administrators with access to those events."}</p>
      </section>}
      {panel === "notifications" && !busy && snapshot?.settings.defaults &&
        (!Array.isArray(snapshot.notification_sources) || !(
          (snapshot.settings.defaults.notify_tickets && snapshot.notification_sources.includes("ticket_history")) ||
          (snapshot.settings.defaults.notify_failures && snapshot.notification_sources.includes("failed_operations"))
        )) && <p role="status">{ru ? "Нет доступных включённых источников ленты." : "No enabled feed sources are available."}</p>}
      {panel === "notifications" && !busy && snapshot?.settings.defaults && Array.isArray(snapshot.notification_sources) &&
        <PlatformNotifications related={related} ru={ru}
          group={editable ? snapshot.settings.defaults.telegram_group : undefined}
          topic={editable ? snapshot.settings.defaults.telegram_topic : undefined}
          tickets={snapshot.settings.defaults.notify_tickets && snapshot.notification_sources.includes("ticket_history")}
          failures={snapshot.settings.defaults.notify_failures && snapshot.notification_sources.includes("failed_operations")} />}
    </section>;
}
