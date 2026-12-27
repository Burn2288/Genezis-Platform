import { useState } from "react";
import { R3Icon } from "./R3";
import { SafeDialog } from "./SafeDialog";

type Mode = "menu" | "user" | "admin";
type View = { lite: boolean; start: Mode };
export function useSpacePreferences(subject: string | null) {
  const key = "genezis.view.v3." + subject;
  const [view, set] = useState<View>(() => {
    try {
      const saved = JSON.parse(localStorage.getItem(key) ?? "{}");
      return { lite: saved.lite === true, start:
        saved.start === "admin" || saved.start === "user" ? saved.start : "menu" };
    } catch {
      return { lite: false, start: "menu" };
    }
  });
  const [temporary, warn] = useState(false);
  const update = (next: View) => {
    set(next);
    try {
      localStorage.setItem(key, JSON.stringify(next));
      warn(false);
    } catch { warn(true); }
  };
  return { view, temporary, update };
}

export function SpacePicker({ ru, user, admin }: {
  ru: boolean; user: () => void; admin: () => void;
}) {
  return (
    <main id="main-content" className="r3-picker">
      <div className="r3-mark">
        <R3Icon name="logo" size={49} />
        <strong>GENEZIS<small>PLATFORM</small></strong>
        <h1>{ru ? "Выберите пространство" : "Choose a workspace"}</h1>
      </div>
      <div className="r3-grid">
        <button type="button" className="r3-tile" onClick={user}>
          <R3Icon name="user" size={44} />
          <strong>{ru ? "Зайти как" : "Enter as"}<br />{ru ? "пользователь" : "user"}</strong>
        </button>
        <button type="button" className="r3-tile" onClick={admin}>
          <R3Icon name="shield" size={44} />
          <strong>{ru ? "Админ" : "Admin"}<br />{ru ? "панель" : "panel"}</strong>
        </button>
      </div>
    </main>
  );
}

export function PersonalOptions({ ru, prefs, admin, switchSpace, settings }: {
  ru: boolean; prefs: ReturnType<typeof useSpacePreferences>; admin: boolean;
  switchSpace?: () => void; settings?: () => void;
}) {
  const [open, show] = useState(false);
  const { view, update, temporary } = prefs;
  const title = ru ? "Личные настройки" : "Preferences";
  const modes: Mode[] = ["menu", "admin", "user"];
  const labels = ru ? ["Меню", "Админка", "Пользователь"] : ["Menu", "Admin", "User"];
  return <>
    <button type="button" className="r3-options" aria-haspopup="dialog" onClick={() => show(true)}>
      <R3Icon name="set" size={15} />{title}
    </button>
    <SafeDialog open={open} title={title} onClose={() => show(false)}>
      <div className="r3-cap">{ru ? "Вид интерфейса" : "Appearance"}</div>
      <div className="r3-segment">
        {["Lite", "Pro"].map((mode, i) => <button type="button" key={mode}
          aria-pressed={view.lite === (i === 0)}
          onClick={() => update({ ...view, lite: i === 0 })}>{mode}</button>)}
      </div>
      <small>{view.lite ? (ru ? "Меньше подсказок" : "Fewer hints")
        : (ru ? "Названия разделов и короткие пояснения" : "Section names and short explanations")}</small>
      <div className="r3-cap">{ru ? "Выход без активности" : "Idle timeout"}</div>
      <p>{ru ? "Срок сеанса задаёт сервер. Изменить его здесь нельзя." : "The server controls session duration."}</p>
      {switchSpace && <>
        <div className="r3-cap">{ru ? "Запускать по умолчанию" : "Start in"}</div>
        <div className="r3-segment">
          {modes.map((mode, i) => <button key={mode} type="button"
            aria-pressed={view.start === mode}
            onClick={() => update({ ...view, start: mode })}>{labels[i]}</button>)}
        </div>
        <small>{ru ? "При следующем запуске на этом устройстве" : "Next time on this device"}</small>
      </>}
      {temporary && <p role="status">{ru ? "Настройки действуют до закрытия приложения." : "Changes last until you close the app."}</p>}
      {settings && <button type="button" className="at-link" onClick={() => { show(false); settings(); }}>
        {ru ? "Язык и доступность" : "Language and accessibility"}
      </button>}
      {switchSpace && <button type="button" className="r3-primary" onClick={() => { show(false); switchSpace(); }}>
        {admin ? (ru ? "Перейти в пользовательский интерфейс" : "Switch to user view")
          : (ru ? "Перейти в админ-панель" : "Switch to admin view")}
      </button>}
    </SafeDialog>
  </>;
}
