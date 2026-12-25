import { useRef, useState } from "react";
import { callContract, newRequestId } from "../api/client";

type Presentation = {
  name: string; description: string; greeting: string; launch_label: string; default_locale: string;
};
type Access = {
  registration_open: boolean; closed_testing: boolean; allowed_ids: string[];
  maintenance: boolean; maintenance_message: string;
};
type Snapshot = {
  subject_id: string; can_edit: boolean; settings: { version: number; presentation: Presentation; access?: Access };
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

export function PlatformSettings({ subject, owner, locale }: {
  subject: string; owner: boolean; locale: "ru" | "en";
}) {
  const ru = locale === "ru";
  const [open, expand] = useState(false);
  const [snapshot, set] = useState<Snapshot>();
  const [draft, edit] = useState<Presentation>();
  const [access, setAccess] = useState<Access>();
  const [confirmed, confirm] = useState(false);
  const [busy, wait] = useState(false);
  const [error, fail] = useState("");
  const [saved, notify] = useState(false);
  const pending = useRef(false);
  const editable = owner && snapshot?.can_edit === true;
  const accessChanged = !!(access && snapshot?.settings.access && !sameAccess(access, snapshot.settings.access));
  const accessReady = !accessChanged || (!!access && validAccess(access) && confirmed);
  function changeAccess(next: Access) {
    setAccess(next);
    confirm(false);
    notify(false);
  }
  const dirty = accessChanged || !!(draft && snapshot && !same(draft, snapshot.settings.presentation));
  const change = (p: Presentation) => { edit(p); notify(false); };
  async function load(save = false) {
    if (pending.current || (save && (!editable || !accessReady || !draft || !dirty || !valid(draft)))) return;
    pending.current = true;
    wait(true);
    fail("");
    notify(false);
    try {
      const version = snapshot?.settings.version;
      const { result } = await callContract<Snapshot>("FT.platform.admin.v1", {
        request_id: newRequestId("platform-settings"),
        ...(save ? { operation: "settings_update", expected_version: version, input: draft, ...(accessChanged && { access }) }
          : { operation: "settings_read" }),
      }, { mutation: true });
      if (result.subject_id !== subject || typeof result.can_edit !== "boolean" ||
          !Number.isSafeInteger(result.settings.version) || result.settings.version < 1 ||
          (result.settings.access !== undefined && (!owner || !result.can_edit || !validAccess(result.settings.access))) ||
          (save && accessChanged && (!result.settings.access || !access || !sameAccess(access, result.settings.access))) ||
          !valid(result.settings.presentation) || (save && (!version || !draft || !result.can_edit ||
            result.settings.version !== version + 1 || !same(result.settings.presentation, draft)))) throw Error();
      setAccess(result.settings.access);
      confirm(false);
      set(result);
      edit(result.settings.presentation);
      notify(save);
    } catch (e) {
      set(undefined);
      setAccess(undefined);
      edit(undefined);
      const status = (e as { httpStatus?: number })?.httpStatus;
      fail(status === 409
        ? (ru ? "Настройки уже изменились. Загрузите актуальную версию." : "Settings changed. Reload the latest version.")
        : status === 403 ? (ru ? "Нет доступа к настройкам." : "Settings access denied.")
        : (ru ? "Не удалось подтвердить настройки. Обновите данные." : "Unable to verify settings. Reload data."));
    } finally {
      pending.current = false;
      wait(false);
    }
  }
  return <>
    <button className="at-link" type="button" disabled={busy} aria-expanded={open}
      onClick={() => { expand(!open); if (!open) void load(); else { set(undefined); edit(undefined); setAccess(undefined); confirm(false); } }}>
      {ru ? "Настройки платформы" : "Platform settings"} <span aria-hidden="true">{open ? "−" : "+"}</span>
    </button>
    {open && <section className="at-box ft-command" data-testid="platform-settings">
      {busy && <p role="status">{ru ? "Проверяем настройки…" : "Checking settings…"}</p>}
      {error && <p role="alert">{error}</p>}
      {draft && snapshot && <form className="ft-command" onSubmit={e => { e.preventDefault(); void load(true); }}>
        <h2>{ru ? "Основная информация" : "Basic information"} · v{snapshot.settings.version}</h2>
        {!editable && <p>{ru ? "Только просмотр" : "Read only"}</p>}
        {fields.map(([key, label, english, max]) => {
          const props = {
            value: draft[key], disabled: busy || !editable, maxLength: max, required: key !== "description",
            style: { width: "100%", minWidth: 0, boxSizing: "border-box" as const },
            onChange: (e: React.ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) =>
              change({ ...draft, [key]: e.target.value }),
          };
          return <label key={key}>{ru ? label : english}
            {max > 64 ? <textarea rows={3} {...props} /> : <input type="text" {...props} />}
          </label>;
        })}
        <label>{ru ? "Язык по умолчанию" : "Default language"}
          <select disabled={busy || !editable} value={draft.default_locale}
            onChange={e => change({ ...draft, default_locale: e.target.value })}>
            <option value="ru">Русский</option><option value="en">English</option>
          </select>
        </label>
        <div style={{ overflowWrap: "anywhere", whiteSpace: "pre-wrap" }} data-testid="launch-preview">
          <h3>{ru ? "Предпросмотр запуска" : "Launch preview"}</h3>
          <strong>{draft.name}</strong>
          <p>{draft.description}</p><p>{draft.greeting}</p>
          <span className="at-link">{draft.launch_label}</span>
        </div>
        {editable && access && <fieldset className="ft-command" disabled={busy} style={{ minWidth: 0 }}>
          <legend>{ru ? "Доступ к платформе" : "Platform access"}</legend>
          <label><input type="checkbox" checked={access.registration_open}
            onChange={e => changeAccess({ ...access, registration_open: e.target.checked })} />
            {ru ? "Разрешить регистрацию" : "Allow registration"}</label>
          {!access.registration_open && <p>{ru ? "Новые пользователи не смогут зарегистрироваться." : "New users cannot register."}</p>}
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
          {accessChanged && <label><input type="checkbox" checked={confirmed} onChange={e => confirm(e.target.checked)} />
            {ru ? "Подтверждаю изменение условий доступа" : "Confirm access changes"}</label>}
        </fieldset>}
        {editable && !valid(draft) && <p role="alert">{ru
          ? "Заполните обязательные поля простым текстом без разметки и пробелов по краям."
          : "Complete required fields with plain text and remove leading or trailing spaces."}</p>}
        {editable && <button disabled={busy || !dirty || !accessReady || !valid(draft)}>{ru ? "Сохранить настройки" : "Save settings"}</button>}
        {dirty && <button disabled={busy} type="button" onClick={() => { change(snapshot.settings.presentation); setAccess(snapshot.settings.access); confirm(false); }}>
          {ru ? "Отменить изменения" : "Discard changes"}
        </button>}
        {saved && <p role="status">{ru ? "Настройки сохранены" : "Settings saved"}</p>}
      </form>}
      {!dirty && <button disabled={busy} type="button" onClick={() => void load()}>
        {ru ? "Обновить настройки" : "Reload settings"}
      </button>}
    </section>}
  </>;
}
