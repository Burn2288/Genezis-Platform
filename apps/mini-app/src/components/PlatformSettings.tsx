import { useRef, useState } from "react";
import { callContract, newRequestId } from "../api/client";

type Presentation = {
  name: string; description: string; greeting: string; launch_label: string; default_locale: string;
};
type Snapshot = {
  subject_id: string; can_edit: boolean; settings: { version: number; presentation: Presentation };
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

export function PlatformSettings({ subject, owner, locale }: {
  subject: string; owner: boolean; locale: "ru" | "en";
}) {
  const ru = locale === "ru";
  const [open, expand] = useState(false);
  const [snapshot, set] = useState<Snapshot>();
  const [draft, edit] = useState<Presentation>();
  const [busy, wait] = useState(false);
  const [error, fail] = useState("");
  const [saved, notify] = useState(false);
  const pending = useRef(false);
  const editable = owner && snapshot?.can_edit === true;
  const dirty = !!(draft && snapshot && !same(draft, snapshot.settings.presentation));
  const change = (p: Presentation) => { edit(p); notify(false); };
  async function load(save = false) {
    if (pending.current || (save && (!editable || !draft || !dirty || !valid(draft)))) return;
    pending.current = true;
    wait(true);
    fail("");
    notify(false);
    try {
      const version = snapshot?.settings.version;
      const { result } = await callContract<Snapshot>("FT.platform.admin.v1", {
        request_id: newRequestId("platform-settings"),
        ...(save ? { operation: "settings_update", expected_version: version, input: draft }
          : { operation: "settings_read" }),
      }, { mutation: true });
      if (result.subject_id !== subject || typeof result.can_edit !== "boolean" ||
          !Number.isSafeInteger(result.settings.version) || result.settings.version < 1 ||
          !valid(result.settings.presentation) || (save && (!version || !draft || !result.can_edit ||
            result.settings.version !== version + 1 || !same(result.settings.presentation, draft)))) throw Error();
      set(result);
      edit(result.settings.presentation);
      notify(save);
    } catch (e) {
      set(undefined);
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
      onClick={() => { expand(!open); if (!open) void load(); else { set(undefined); edit(undefined); } }}>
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
        {editable && !valid(draft) && <p role="alert">{ru
          ? "Заполните обязательные поля простым текстом без разметки и пробелов по краям."
          : "Complete required fields with plain text and remove leading or trailing spaces."}</p>}
        {editable && <button disabled={busy || !dirty || !valid(draft)}>{ru ? "Сохранить настройки" : "Save settings"}</button>}
        {dirty && <button disabled={busy} type="button" onClick={() => change(snapshot.settings.presentation)}>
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
