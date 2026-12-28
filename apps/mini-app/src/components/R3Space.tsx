import "./R5Shell.css";
import "./R7Shell.css";
import { SettingsView } from "../screens/SettingsView";
import { createContext, useEffect, useState } from "react";
import { R3Icon } from "./R3";
import { SafeDialog } from "./SafeDialog";

export const R7Trail = createContext(false);

const shortcutHints: Record<string, [string, string]> = {
  bolt: ["Автоматизация", "Automation"],
  graph: ["Динамика", "Trends"],
  chat: ["Переписка", "Conversations"],
  shield: ["Правила входа", "Entry rules"],
  log: ["Рассмотрение", "Review"],
  team: ["Ограничения", "Restrictions"],
};

export function R7ShortcutHint({icon, ru}: {icon:string; ru:boolean}) {
  const hint = shortcutHints[icon];
  return hint ? <small data-r7-hint="">{hint[ru ? 0 : 1]}</small> : null;
}

type Mode = "menu" | "user" | "admin";
type View = { lite: boolean; start: Mode };
export function useSpacePreferences(subject: string | null) {
  const key = "genezis.view.v3." + subject;
  function read(): View {
    try {
      const saved = JSON.parse(localStorage.getItem(key) ?? "{}");
      return { lite: saved.lite === true, start:
        saved.start === "admin" || saved.start === "user" ? saved.start : "menu" };
    } catch {
      return { lite: false, start: "menu" };
    }
  }
  const [savedView, set] = useState(() => ({ key, view: read() }));
  const view = savedView.key === key ? savedView.view : read();
  const [temporary, warn] = useState(false);
  const [notice, notify] = useState<{field:"lite" | "start"} | null>(null);
  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => notify(null), 2200);
    return () => window.clearTimeout(timer);
  }, [notice]);
  useEffect(() => {
    warn(false);
    notify(null);
  }, [key]);
  const update = (next: View) => {
    if (!subject) return;
    if (next.lite === view.lite && next.start === view.start && !temporary) return;
    const field = next.lite !== view.lite ? "lite" : "start";
    set({key, view:next});
    try {
      localStorage.setItem(key, JSON.stringify(next));
      warn(false);
      notify({field});
    } catch { warn(true); notify(null); }
  };
  return { view, temporary, update, notice };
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
      <div className="r3-grid r6-picker">
        <button type="button" className="r3-tile" onClick={user}>
          <R3Icon name="user" size={24} />
          <strong>{ru ? "Пользователь" : "User"}</strong>
          <small>{ru ? "Проекты и сообщества" : "Projects and communities"}</small>
        </button>
        <button type="button" className="r3-tile" onClick={admin}>
          <R3Icon name="shield" size={24} />
          <strong>{ru ? "Админ-панель" : "Admin panel"}</strong>
          <small>{ru ? "Управление платформой" : "Platform management"}</small>
        </button>
      </div>
    </main>
  );
}

export function PersonalOptions({ ru, prefs, admin, switchSpace }: {
  ru: boolean; prefs: ReturnType<typeof useSpacePreferences>; admin: boolean;
  switchSpace?: () => void; settings?: () => void;
}) {
  const [open, show] = useState(false);
  const { view, update, temporary } = prefs;
  const title = ru ? "Личные настройки" : "Preferences";
  const modes: Mode[] = ["menu", "admin", "user"];
  const labels = ru ? ["Меню", "Админ", "Пользователь"] : ["Menu", "Admin", "User"];
  const launchLabel = ru
    ? "При следующем запуске начать с"
    : "On next launch, start with";
  return <>
    <button type="button" className="r3-options" aria-haspopup="dialog" onClick={() => show(true)}>
      <R3Icon name="set" size={15} />{title}
    </button>
    <SafeDialog open={open} title={title} onClose={() => show(false)}>
      <div className="r6-preferences">
      {admin && <Appearance ru={ru} prefs={prefs} />}
      {switchSpace && <>
        <div className="r3-cap r7-caption">
          <span style={{textTransform:"none",letterSpacing:0,fontSize:14,
            fontWeight:500,color:"var(--ink-primary, inherit)"}}>
            {launchLabel}
          </span>
          <small role="status">{prefs.notice?.field === "start" &&
            (ru ? "Сохранено" : "Saved")}</small>
        </div>
        <div className="r3-segment" role="group" aria-label={launchLabel}
          style={{display:"grid",gridTemplateColumns:"minmax(0,1fr) minmax(0,1fr) minmax(0,1.55fr)"}}>
          {modes.map((mode, i) => <button key={mode} type="button"
            aria-pressed={view.start === mode}
            style={{minWidth:0,minHeight:44,whiteSpace:"normal",overflowWrap:"anywhere"}}
            onClick={() => update({ ...view, start: mode })}>{labels[i]}</button>)}
        </div>
        {!temporary && <small className="r6-meta">
          {ru ? "Выбор действует на этом устройстве" : "Applies to this device"}
        </small>}
      </>}
      {temporary && <p role="status">{ru ? "Настройки действуют до закрытия приложения." : "Changes last until you close the app."}</p>}
      {switchSpace && <button type="button" className="r5-switch" onClick={() => { show(false); switchSpace(); }}>
        {admin ? (ru ? "В режим пользователя" : "Switch to user mode")
          : (ru ? "В админ-панель" : "Open admin panel")}
      </button>}
      </div>
      {open && <SettingsView embedded />}
    </SafeDialog>
  </>;
}

import { callContract, newRequestId } from "../api/client";
import { personalProjects, type Workspace, type ProjectEventKind } from "../api/ftProjects";
import { PlatformNotifications, type NoticeLink } from "./PlatformNotifications";

const eventLabels: Record<ProjectEventKind, [string, string]> = {
  created: ["Проект создан", "Project created"],
  edited: ["Карточка обновлена", "Project details updated"],
  activated: ["Проект активирован", "Project activated"],
  registered: ["Ресурс зарегистрирован", "Resource registered"],
  verified: ["Права бота подтверждены", "Bot permissions verified"],
  unconfirmed: ["Права бота не подтверждены", "Bot permissions unconfirmed"],
  staged: ["Привязка подготовлена", "Binding staged"],
  connected: ["Бот подключён", "Bot connected"],
  disconnected: ["Бот отключён", "Bot disconnected"],
};

type Feed =
  | { workspace: Workspace; events: { project: string; name: string; at: number; kind: ProjectEventKind }[] }
  | { tickets: boolean; failures: boolean }
  | "error";

async function notices(subject: string, admin: boolean, signal: AbortSignal): Promise<Feed> {
  if (!admin) {
    const workspace = await personalProjects({ op: "list" }, signal);
    return { workspace, events: workspace.projects.flatMap(p => (p.recent_events ?? []).map(e => ({
      ...e, name: p.name, project: p.project_id,
    }))).sort((a, b) => b.at - a.at).slice(0, 10) };
  }
  const { result } = await callContract<{
    subject_id: string; notification_sources?: string[];
    settings: { defaults?: { notify_tickets: boolean; notify_failures: boolean } };
  }>("FT.platform.admin.v1", {
    request_id: newRequestId("platform-settings"), operation: "settings_read",
  }, { mutation: true });
  const sources = result.notification_sources;
  const defaults = result.settings.defaults;
  if (result.subject_id !== subject || !Array.isArray(sources) || !defaults) return "error";
  return {
    tickets: defaults.notify_tickets === true && sources.includes("ticket_history"),
    failures: defaults.notify_failures === true && sources.includes("failed_operations"),
  };
}

// Atlas remounts the bell on route changes. Keep only the last scroll offset.
let journal: { subject: string; origin: string; top: number } | undefined;

export function NoticeBell({ subject, admin, ru, onProject, related }: {
  onProject: (workspace: Workspace, id: string) => void;
  related?: NoticeLink;
  subject: string; admin: boolean; ru: boolean;
}) {
  const [open, show] = useState(() => !admin && journal?.subject === subject &&
    journal.origin === location.href);
  useEffect(() => {
    if (admin || journal?.subject !== subject ||
        (journal.origin !== location.href && !location.pathname.endsWith("/projects"))) journal = undefined;
  }, [admin, subject]);
  const [feed, set] = useState<Feed>();
  const [attempt, retry] = useState(0);
  const title = ru ? "Уведомления" : "Notifications";
  useEffect(() => {
    if (!open) return;
    const controller = new AbortController();
    const receive = (value: Feed) => { if (!controller.signal.aborted) set(value); };
    void notices(subject, admin, controller.signal).then(receive, () => receive("error"));
    return () => controller.abort();
  }, [open, admin, subject, attempt]);
  return <>
    <button type="button" className="r3-bell" aria-label={title} aria-haspopup="dialog"
      onClick={() => { set(undefined); show(true); }}><R3Icon name="bell" /></button>
    <SafeDialog title={title} open={open} onClose={() => show(false)}>
      {open && (!feed ? <p role="status">{ru ? "Загрузка…" : "Loading…"}</p>
        : feed === "error" ? <>
          <p role="alert">{ru ? "Уведомления недоступны" : "Notifications unavailable"}</p>
          <button className="r3-primary" type="button" onClick={() => {
            set(undefined); retry(n => n + 1);
          }}>{ru ? "Повторить" : "Retry"}</button>
        </> : "events" in feed ? feed.events.length ? <div className="r5-journal r6-list r6-feed"
          ref={node => {
            if (node && journal?.subject === subject) {
              node.scrollTop = journal.top;
              journal = undefined;
            }
          }}>
          {feed.events.map((e, i) => <button type="button" className="r6-row" key={i} onClick={event => {
            journal = { subject, origin: location.href, top: event.currentTarget.parentElement?.scrollTop ?? 0 };
            show(false);
            onProject(feed.workspace, e.project);
          }}>
            <span className="r6-copy"><strong>{eventLabels[e.kind][ru ? 0 : 1]}</strong>
              <small className="r6-meta">{ru ? "Проект · " : "Project · "}<bdi>{e.name}</bdi></small>
              <time className="r6-meta">{new Date(e.at * 1000).toLocaleString(ru ? "ru-RU" : "en-GB",
                {dateStyle:"short", timeStyle:"short"})}</time>
            </span>
            <R3Icon name="go" size={16} />
          </button>)}
        </div> : <p>{ru ? "Нет недавних событий проектов" : "No recent project events"}</p>
        : feed.tickets || feed.failures ? <PlatformNotifications ru={ru} related={related} {...feed} />
        : <p>{ru ? "Нет включённых источников" : "No sources enabled"}</p>)}
    </SafeDialog>
  </>;
}

export const AppearanceContext = createContext<ReturnType<typeof useSpacePreferences> | null>(null);
export function Appearance({ru, prefs}: {ru:boolean; prefs:ReturnType<typeof useSpacePreferences>}) {
  const {view,update} = prefs;
  return <>
      <div className="r3-cap r7-caption">
        {ru ? "Вид интерфейса" : "Appearance"}
        <small role="status">{prefs.notice?.field === "lite" &&
          (ru ? "Сохранено" : "Saved")}</small>
      </div>
      <div className="r3-segment" role="group" aria-label={ru ? "Вид интерфейса" : "Appearance"}>
        {["Lite", "Pro"].map((mode, i) => <button type="button" key={mode}
          aria-pressed={view.lite === (i === 0)}
          onClick={() => update({ ...view, lite: i === 0 })}>{mode}</button>)}
      </div>
      <small className="r6-meta">{view.lite
        ? (ru ? "Только названия разделов" : "Section names only")
        : (ru ? "Названия и короткие пояснения" : "Names and short descriptions")}</small>
  </>;
}
