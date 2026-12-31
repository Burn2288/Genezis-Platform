import { R7Hint } from "./R7Support";
import { useContext } from "react";
import { createPortal } from "react-dom";
import { R7Trail } from "./R3Space";
import { ComposeTarget } from "../screens/SupportView";
import "./R51.css";
import "./R82Shell.css";
import "./R85Shell.css";
import { scrollBehavior, useRouteScroll } from "./R85Scroll";
import { ProfileLevels } from "./ProfileLevels";
import { SafeDialog } from "./SafeDialog";
import { observeSession } from "../api/sessionBoundary";
import { callContract, newRequestId } from "../api/client";
import type { ProjectReadResult } from "../api/types";
import { discardDrafts } from "./sessionDraft";
import { Platform, Related, usePlatform } from "./Platform";
import { useRef, useLayoutEffect, useState, type ReactNode } from "react";
import { useI18n } from "../i18n";
import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";
import { PlatformHelp } from "./PlatformHelp";
import { PersonalHelp, ProjectFAQ, supportZone } from "./PersonalHelp";
import { StaffQueue } from "../screens/SupportView";
import { PersonalProjects, type ProjectEntry } from "./PersonalProjects";
import { R5Home } from "./R5Home";
import { ProjectEntryControl } from "../screens/ProjectEntryControl";
import { TeamInvitationEntry } from "../screens/TeamPersonal";
import { ApplicantForm } from "./ApplicantForm";
import { ApplicantEntry, InviteApplicant } from "./ApplicantEntry";
import { LegacyAccess } from "./LegacyAccess";
import { OwnerWorkspace } from "./OwnerWorkspace";
import { AppearanceContext, NoticeBell, PersonalOptions, SpacePicker, useSpacePreferences } from "./R3Space";
import { WorkspaceSummary } from "./WorkspaceSummary";
import "./Projects51.css";
import "./S3R6.css";
import { R3Icon, R3Row, R3Title } from "./R3";

function R82ScrollTop({ ru }: { ru: boolean }) {
  const anchor = useRef<HTMLSpanElement>(null);
  const active = useRef<HTMLElement | null>(null);
  const up = useRef<HTMLButtonElement>(null);

  useLayoutEffect(() => {
    const shell = anchor.current?.closest(".atlas");
    const main = shell?.querySelector<HTMLElement>(":scope > main");
    if (!main) return;

    let frame = 0;
    const excluded = 'dialog, [role="dialog"], [aria-modal="true"]';

    const update = () => {
      frame = 0;
      const area = active.current;

      if (area && (!main.contains(area) || !area.getClientRects().length)) {
        active.current = null;
      }

      const target = active.current;
      const viewport = target?.clientHeight ?? window.innerHeight;
      const offset = target?.scrollTop ?? window.scrollY;
      const height = target?.scrollHeight ??
        (document.scrollingElement?.scrollHeight ?? 0);

      const end = Math.min(240, viewport * 0.45, height - viewport);
      const depth = end > 160 ? Math.max(0, Math.min(1, (offset - 40) / (end - 40))) : 0;
      const button = up.current;
      if (!button) return;
      button.style.setProperty("--depth", String(depth));
      button.disabled = depth < 0.5;
    };

    const schedule = () => {
      if (!frame) frame = window.requestAnimationFrame(update);
    };

    const onScroll = (event: Event) => {
      const target = event.target;

      if (target === document || target === window ||
          target === document.scrollingElement) {
        active.current = null;
      } else if (target instanceof HTMLElement &&
                 main.contains(target) &&
                 !target.closest(excluded)) {
        if (target.scrollHeight <= target.clientHeight + 1) return;
        const overflow = window.getComputedStyle(target).overflowY;
        if (overflow !== "auto" && overflow !== "scroll") return;
        active.current = target;
      } else {
        return;
      }

      schedule();
    };

    const resize = typeof ResizeObserver === "undefined"
      ? null : new ResizeObserver(schedule);
    resize?.observe(main);

    const changes = new MutationObserver(schedule);
    changes.observe(main, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ["hidden", "aria-hidden"],
    });

    window.addEventListener("scroll", onScroll, true);
    window.addEventListener("resize", schedule);
    update();

    return () => {
      window.removeEventListener("scroll", onScroll, true);
      window.removeEventListener("resize", schedule);
      resize?.disconnect();
      changes.disconnect();
      if (frame) window.cancelAnimationFrame(frame);
    };
  }, []);

  const goUp = () => {
    const shell = anchor.current?.closest(".atlas");
    const main = shell?.querySelector<HTMLElement>(":scope > main");
    if (!main) return;

    const area = active.current;
    const options: ScrollToOptions = {
      top: 0,
      behavior: scrollBehavior(),
    };

    if (area && main.contains(area) && area.getClientRects().length) {
      area.scrollTo(options);
    } else {
      window.scrollTo(options);
    }
  };

  return <>
    <span ref={anchor} hidden />
    <button ref={up} type="button" className="r82-up"
        aria-label={ru ? "Наверх" : "Back to top"}
        title={ru ? "Наверх" : "Back to top"}
        onClick={goUp}>
        <R3Icon name="up" />
      </button>
  </>;
}

function R82RouteBack({ label, onBack }: {
  label: string;
  onBack: () => void;
}) {
  const anchor = useRef<HTMLSpanElement>(null);
  const [heading, setHeading] = useState<HTMLElement | null>(null);

  useLayoutEffect(() => {
    const main = anchor.current?.closest("main");
    if (!main) return;

    const sync = () => {
      const candidates = main.querySelectorAll<HTMLElement>(
        "h1"
      );

      const target = Array.from(candidates).find(node =>
        !node.closest('[hidden], [aria-hidden="true"], dialog, [role="dialog"]') &&
        node.getClientRects().length > 0
      ) ?? null;

      setHeading(previous => previous === target ? previous : target);
    };

    sync();
    const observer = new MutationObserver(sync);
    observer.observe(main, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ["hidden", "aria-hidden"],
    });

    return () => observer.disconnect();
  }, []);

  const button = (
    <button type="button" className="at-back r7-back r82-route-back"
      aria-label={label} onClick={onBack}>
      <span aria-hidden="true">‹</span>
    </button>
  );

  const hasLocalBack = heading?.closest("[data-r4-level]")?.querySelector("[data-r4-back]:not([hidden])")
    ?? heading?.querySelector("[data-r4-back]");
  return <>
    <span ref={anchor} hidden />
    {heading ? (!hasLocalBack && createPortal(button, heading)) : button}
  </>;
}


import { personalProjects, type Workspace } from "../api/ftProjects";
import { ParticipantsView } from "../screens/ParticipantsView";
import { PersonalGroupPicker } from "../screens/PersonalMigrationView";
import { isHomeRoute, type AppRoute } from "../router";

import "../styles/atlas.css";
import "../styles/r3.css";
import { canCloseMiniApp, closeMiniApp } from "../bridge/telegram";

const messages = {
  ru: {
    home: "Главная",
    projects: "Проекты",
    support: "Поддержка",
    profile: "Профиль",
    profileData: "Данные профиля и имя",
    checkingSession: "Проверяем сессию…",
    unavailable: "Сервис временно недоступен",
    checkSession:
      "Проверьте сессию, чтобы продолжить. Если вы отправляли изменения, проверьте результат перед повторной отправкой.",
    retry: "Повторить попытку",
    wait: "Подождите немного и попробуйте ещё раз.",
    signingIn: "Входим в аккаунт…",
    denied: "Нет доступа",
    expired: "Сессия истекла",
    signedOut: "Вы вышли из GENEZIS",
    unconfirmedExit: "Сервер не подтвердил выход",
    exitHint: "Чтобы войти снова, закройте окно и нажмите GENEZIS в чате с @GenezisPlatformBot.",
    exitWarning: "Сеанс на сервере может оставаться активным. Закройте окно. Откройте GENEZIS из бота и повторите выход, если проект снова доступен.",
    reopen: "Закройте это окно и снова нажмите GENEZIS в чате с @GenezisPlatformBot. Вход выполнится автоматически.",
    closeWindow: "Закрыть окно",
    telegramLogin: "Вход через Telegram",
    askOwner: "Уточните у владельца, какой аккаунт добавлен в список доступа.",
    openBot:
      "Откройте приложение в @GenezisPlatformBot. Вход выполнится автоматически.",
    signInAgain: "Войти снова",
    restricted: "Раздел пока недоступен для вашего аккаунта.",
    missingPage: "Страница не найдена",
    oldLink: "Ссылка могла устареть. Откройте нужный раздел с главной.",
    openFromProject: "Откройте нужный проект и выберите раздел в его меню.",
    backHome: "На главную",
    loadingProjects: "Загружаем проекты…",
    emptyProjects: "В списке пока нет проектов.",
    projectsError: "Не удалось получить список проектов.",
    checkingAccess: "Проверяем доступ…",
    chooseSpace: "Выберите пространство",
    switchSpace: "Чтобы вернуться к выбору, на главной нажмите «Сменить пространство».",
    personal: "Личное пространство",
    owner: "Платформа владельца",
    admin: "Платформа администратора",
    loadingSpaces: "Загружаем пространства…",
    managePlatform: "Управление платформой",
    spacesError: "Не удалось загрузить доступные пространства.",
    refreshAccess: "Обновить доступ",
    newProject: "Новый проект",
    availableCommunities: "Доступные сообщества",
    staffProjects: "Я в команде",
    loadingCommunity: "Загружаем сообщество…",
    community: "Сообщество",
    openCommunity: "Страница сообщества",
    application: "Моя анкета",
    spaces: "Пространства",
    management: "Управление",
    manageProject: "Управление проектом",
    projectSettings: "Настройки проекта",
    advancedSettings: "Дополнительные настройки",
    team: "Команда",
    forms: "Настройки анкеты",
    diagnostics: "Проверка проекта",
    details: "Подробнее о проекте",
    chooseCommunity: "Выберите сообщество",
    openProject: "Откройте доступный проект, чтобы перейти к анкете.",
    goToProjects: "К проектам",
    signedIn: "Вы вошли через Telegram.",
    yourSpaces: "Ваши пространства",
    myProjects: "Мои проекты",
    draft: "Выбран черновик",
    account: "Аккаунт",
    settings: "Настройки",
    plans: "Тарифы",
    logout: "Выйти",
    back: "Назад",
    navigation: "Основные разделы",
  },
  en: {
    home: "Home",
    projects: "Projects",
    support: "Support",
    profile: "Profile",
    profileData: "Profile details and handle",
    checkingSession: "Checking your session…",
    unavailable: "Service temporarily unavailable",
    checkSession:
      "Check your session to continue. If you submitted changes, check whether they went through before trying again.",
    retry: "Try again",
    wait: "Please wait a moment and try again.",
    signingIn: "Signing in…",
    denied: "Access denied",
    expired: "Session expired",
    signedOut: "Signed out of GENEZIS",
    unconfirmedExit: "The server did not confirm sign-out",
    exitHint: "To sign in again, close this window and tap GENEZIS in the chat with @GenezisPlatformBot.",
    exitWarning: "Your server session may still be active. Close this window, reopen GENEZIS from the bot and sign out again if you can still access your project.",
    reopen: "Close this window and tap GENEZIS in the chat with @GenezisPlatformBot to sign in again.",
    closeWindow: "Close window",
    telegramLogin: "Sign in with Telegram",
    askOwner: "Ask the owner which account has access.",
    openBot: "Open the app in @GenezisPlatformBot to sign in automatically.",
    signInAgain: "Sign in again",
    restricted: "This section is unavailable for your account.",
    missingPage: "Page not found",
    oldLink: "This link may be outdated. Open the section from Home.",
    openFromProject: "Open your project and choose a section from its menu.",
    backHome: "Go home",
    loadingProjects: "Loading projects…",
    emptyProjects: "No projects yet.",
    projectsError: "Couldn’t load projects.",
    checkingAccess: "Checking access…",
    chooseSpace: "Choose a workspace",
    switchSpace: "You can switch workspaces from Home.",
    personal: "Personal workspace",
    owner: "Owner dashboard",
    admin: "Admin dashboard",
    loadingSpaces: "Loading workspaces…",
    managePlatform: "Manage platform",
    spacesError: "Couldn’t load your workspaces.",
    refreshAccess: "Check access again",
    newProject: "New project",
    availableCommunities: "Available communities",
    staffProjects: "Projects I help manage",
    loadingCommunity: "Loading community…",
    community: "Community",
    openCommunity: "Community page",
    application: "My application",
    spaces: "Workspaces",
    management: "Management",
    manageProject: "Manage project",
    projectSettings: "Project settings",
    advancedSettings: "Advanced settings",
    team: "Team",
    forms: "Form settings",
    diagnostics: "Project health",
    details: "Project details",
    chooseCommunity: "Choose a community",
    openProject: "Open a project to view the application.",
    goToProjects: "Go to projects",
    signedIn: "You’re signed in with Telegram.",
    yourSpaces: "Your workspaces",
    myProjects: "My projects",
    draft: "Selected draft",
    account: "Account",
    settings: "Settings",
    plans: "Plans",
    logout: "Sign out",
    back: "Back",
    navigation: "Main navigation",
  },
} as const;

const tabs = [
  ["entry", "home", "M3 10 12 3 21 10V21H15V14H9V21H3Z"],
  [
    "projects",
    "projects",
    "M2 6Q2 4 4 4H9L12 7H20Q22 7 22 9V18Q22 20 20 20H4Q2 20 2 18Z",
  ],
  [
    "support",
    "support",
    "M3 14V12A9 9 0 0 1 21 12V17Q21 21 15 21H12M3 12H7V18H5Q3 18 3 16ZM21 12H17V18H20",
  ],
  [
    "profile",
    "profile",
    "M16 7A4 4 0 1 1 8 7A4 4 0 1 1 16 7M4 21Q4 14 12 14T20 21",
  ],
] as const;
type Link = Exclude<AppRoute["kind"], "unavailable" | "unknown">;

// Extend R3's 24px outline set only for destinations without a distinct glyph.
const workspacePaths: Partial<Record<Link, string>> = {
  forms: "M14 3h6v18h-6M3 12h12m-5-5 5 5-5 5",
  queue: "M5 3h10l4 4v14H5ZM14 3v5h5M8 14l3 3 5-6",
  migration: "M3 7h17l-4-4m4 14H3l4 4",
  entryControl: "M5 10h14v11H5ZM8 10V7a4 4 0 0 1 8 0v3m-4 5v2",
  protection: "M3 12q9-15 18 0-9 15-18 0ZM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0",
  team: "M3 7h18v13H3ZM9 7V4h6v3M3 12h18m-9-1v3",
  spaces: "M2 7l10-5 10 5-10 5ZM2 12l10 5 10-5M2 17l10 5 10-5",
  support: "M3 14v-3a9 9 0 0 1 18 0v6q0 4-5 4h-3M3 12h4v6H3ZM21 12h-4v6h4",
  onboarding: "M5 3h14v18H5ZM14 9a2 2 0 1 1-4 0 2 2 0 0 1 4 0M8 17a4 4 0 0 1 8 0",
  diagnostics: "M2 12h5l3-8 4 16 3-8h5",
};

function WorkspaceGroup({ title, rows, children, inline }: {
  title: string; inline?: boolean; rows: ReactNode[]; children?: ReactNode;
}) {
  const visible = rows.filter(Boolean);
  if (!visible.length && !(Array.isArray(children) ? children.some(Boolean) : children)) return null;
  return <section className="r52-group">
    <h2>{title}</h2>
    {(!!visible.length || inline) && <div className={inline ? "r51-list s3-invite-list" : "r51-list"}>
      {visible}
      {inline && children}
    </div>}
    {!inline && children}
  </section>;
}
type Props = {
  route: AppRoute;
  go: (route: AppRoute, options?: { replace?: boolean }) => void;
  back: () => void;
  logout: () => void;
  support: boolean;
  profile: boolean;
  plans: boolean;
  tools: [Link, string, boolean][];
  children: ReactNode;
};

function MemberProjectCard({ project, ru }: { project: string; ru: boolean }) {
  const [detail, show] = useState<ProjectReadResult | null>(null);
  const [loading, wait] = useState(false);
  const [failed, fail] = useState(false);
  async function read() {
    if (loading) return;
    wait(true);
    fail(false);
    show(null);
    try {
      const { result } = await callContract<ProjectReadResult>("CR-01.project.read.v1", {
        request_id: newRequestId("proj-read"),
        scope: { kind: "TENANT", tenant_id: project },
        input: {},
      });
      if (result.project_id !== project || !result.name || result.state !== "ACTIVE") throw Error();
      show(result);
    } catch {
      fail(true);
    } finally {
      wait(false);
    }
  }
  return <section className="at-box">
    <button className="at-link" disabled={loading} onClick={() => detail ? show(null) : void read()}>
      {loading ? (ru ? "Загрузка…" : "Loading…") : detail ? (ru ? "Скрыть карточку" : "Hide details")
        : (ru ? "Карточка проекта" : "Project details")}
    </button>
    {detail && <p role="status">{detail.name} · {ru ? "Активен" : "Active"} · {ru ? "Версия" : "Version"} {detail.version}</p>}
    {failed && <p role="alert">{ru ? "Карточка недоступна. Обновите права в проекте." : "Project details unavailable. Refresh project access."}</p>}
  </section>;
}

export function Atlas(props: Props) {
  const copy = messages[useI18n().locale];
  const session = useSession();
  const home = useHome();
  const [blocked, block] = useState(false);
  const [checking, check] = useState(false);
  const pending = useRef(false);
  const failures = useRef(0);
  const signedIn = session.authenticated && session.operatorUI;
  useLayoutEffect(() => {
    if (!signedIn) return;
    return observeSession((status) => {
      failures.current++;
      if (status === 401) session.handleUnauthenticated();
      else block(true);
    });
  }, [signedIn, session.handleUnauthenticated]);

  async function verify() {
    if (pending.current || session.loading) return;
    pending.current = true;
    check(true);
    const generation = failures.current;
    try {
      if (!(await session.readSession())) {
        block(true);
        return;
      }
      const member = home.activeProject?.presentation_role === "MEMBER" &&
        home.activeProject.project_id.startsWith("ft-project-");
      if ((blocked || member) && generation === failures.current) await home.refreshHome();
      if (generation === failures.current) block(false);
    } finally {
      pending.current = false;
      check(false);
    }
  }

  useLayoutEffect(() => {
    if (!signedIn || blocked) return;
    const resume = () => {
      if (document.visibilityState === "visible") void verify();
    };
    const restore = (event: PageTransitionEvent) => {
      if (event.persisted) resume();
    };
    document.addEventListener("visibilitychange", resume);
    window.addEventListener("pageshow", restore);
    return () => {
      document.removeEventListener("visibilitychange", resume);
      window.removeEventListener("pageshow", restore);
    };
  });

  return (
    <>
      {signedIn && (blocked || checking) && (
        <div className="atlas at-entry" data-mode="entry">
          <main>
            {checking ? (
              <p role="status">{copy.checkingSession}</p>
            ) : (
              <section className="at-box" role="alert">
                <h1>{copy.unavailable}</h1>
                <p>{copy.checkSession}</p>
                <button
                  disabled={session.loading}
                  onClick={() => void verify()}
                >
                  {copy.retry}
                </button>
              </section>
            )}
          </main>
        </div>
      )}
      {(!signedIn || !blocked) && (
        <div hidden={signedIn && checking}>
          <AtlasContent {...props} />
        </div>
      )}
    </>
  );
}

function AtlasContent({
  route,
  go,
  back,
  logout,
  support,
  profile,
  plans,
  tools,
  children,
}: Props) {
  const { locale, t } = useI18n();
  const copy = messages[locale];
  const session = useSession(),
    home = useHome();
  const platform = usePlatform();
  const [confirmExit, askExit] = useState(false);
  const [personal, enter] = useState(false);
  const kind = route.kind;
  const r7Trail = useContext(R7Trail);
  const requested = useRef<{projectId:string;communityId:string} | null>(null);
  useLayoutEffect(() => { if (route.kind !== "support" || !route.project) requested.current = null; }, [route]);
  useLayoutEffect(() => { if (kind !== "profile") askExit(false); }, [kind]);
  const prefs = useSpacePreferences(session.subjectId);
  const canSwitch = !!(platform.allowed && platform.context?.subject_id === session.subjectId &&
    platform.context?.spaces.some(s => s.kind === "personal"));
  const launch = useRef(kind === "entry" || isHomeRoute(route));
  useLayoutEffect(() => {
    if (!launch.current) return;
    if (kind !== "entry" && !isHomeRoute(route)) {
      launch.current = false;
      return;
    }
    if (!platform.context && !platform.error) return;
    launch.current = false;
    if (!canSwitch || prefs.view.start === "user") enter(true);
    else if (prefs.view.start === "admin") go({ kind: "platform" });
  }, [kind, route, canSwitch, go, platform.context, platform.error, prefs.view.start]);
  const opening = useRef<AbortController | null>(null);
  const [openingProject, setOpeningProject] = useState(false);
  const [openFailed, setOpenFailed] = useState(false);
  useLayoutEffect(() => {
    setOpenFailed(false);
    setOpeningProject(false);
    return () => {
      opening.current?.abort();
      opening.current = null;
    };
  }, [kind, personal, session.sessionKey]);
  // A direct visit already loads context on mount. On subsequent entries,
  // including browser history, keep the previous context out of Platform.
  const [enteredPlatform, setEnteredPlatform] = useState(kind === "platform");
  useLayoutEffect(() => {
    if (!platform.context || platform.context.subject_id !== session.subjectId || canSwitch) return;
    if (prefs.view.start === "admin") prefs.update({ ...prefs.view, start: "menu" });
    if (kind === "platform" && enteredPlatform) {
      enter(true);
      go({ kind: "entry" }, { replace: true });
    }
  }, [kind, enteredPlatform, platform.context, canSwitch, go, prefs, session.subjectId]);
  useLayoutEffect(() => {
    if (kind === "platform" && !enteredPlatform) platform.reload();
    setEnteredPlatform(kind === "platform");
  }, [kind, enteredPlatform, platform.reload]);
  const [resumeTarget, setResumeTarget] = useState<string | null>(null);
  // selectProject clears the home snapshot while renewing project permissions.
  // Keep only the user's destination across that remount, never the old rights.
  const [connectionTarget, setConnectionTarget] = useState<string | null>(null);
  useLayoutEffect(() => {
    if (kind !== "setup" || home.lastError || home.isOffline) setConnectionTarget(null);
  }, [kind, home.lastError, home.isOffline]);
  useLayoutEffect(() => {
    if (kind !== "profile" || profile || home.lastError) setResumeTarget(null);
  }, [kind, profile, home.lastError]);
  useRouteScroll(kind);
  // Atlas is keyed by subject and session. Consume a snapshot only on the
  // immediate navigation, never when returning via browser history.
  const [entry, setEntry] = useState<ProjectEntry | null>(null);
  const [projectListVisit, setProjectListVisit] = useState(0);
  // Only the history entry that opened management can resume this wizard.
  // Keep identifiers in this session, never in the URL or browser history.
  const wizard = useRef<{ marker: string; id: string; community: string } | null>(null);
  const origin = wizard.current;
  const returning = kind === "projects" && origin && typeof window !== "undefined" &&
    window.history.state?.ftWizard === origin.marker ? origin : null;
  useLayoutEffect(() => {
    if (kind === "projects") wizard.current = null;
  }, [route]);
  // Selecting a draft does not create a tenant session. The previous personal
  // workspace can still be in the home snapshot until activation completes.
  const [draftName, setDraftName] = useState<string | null>(null);
  useLayoutEffect(() => {
    if (entry) setEntry(null);
  }, [entry]);
  const context = home.homeContext;
  const project = home.activeProject;
  const stagedPersonal = context?.subject_id === session.subjectId &&
    project?.state === "STAGED" && project.project_id.startsWith("ft-project-");
  const draftSelected = stagedPersonal || (draftName !== null && (!project ||
    (project.presentation_role === "OWNER" && project.project_id.startsWith("ft-project-"))));
  const active =
    !draftSelected &&
    home.viewState === "READY" &&
    !home.isOffline &&
    !home.lastError &&
    context?.subject_id === session.subjectId &&
    project?.project_id &&
    project.project_id === context?.active_project_id &&
    project.community_id &&
    project.community_id === context.active_community_id &&
    project.community_id === home.activeCommunityId &&
    project.community_id === home.homeRead?.community_id
      ? project
      : null;
  const participant =
    active && ["MEMBER", "APPLICANT"].includes(active.presentation_role);
  const serviceTools =
    active &&
    ["OWNER", "ADMIN", "MODERATOR"].includes(active.presentation_role);

  const canReadForm =
    home.hasPermittedAction("CR-04.form.versions.list.v1") ||
    home.hasPermittedAction("CR-04.form.draft.save.v1") ||
    home.hasPermittedAction("CR-04.form.publish.v1");
  const manage =
    active && ["OWNER", "ADMIN"].includes(active.presentation_role);
  const personalMember = active?.state === "ACTIVE" && active.presentation_role === "MEMBER" &&
    active.project_id.startsWith("ft-project-");
  const memberRead = (command: string) => personalMember &&
    home.permittedActions.some(a => a.command_id === command && a.resource_id === null);
  const memberTeam = memberRead("CR-12.team.list.v1");
  const diagnostics = manage && context?.diagnostics_permitted === true;
  const spaces = active && home.hasPermittedAction("space.list");
  const canListPeople = serviceTools && active?.state === "ACTIVE" && home.hasPermittedAction("access.read");
  const staffSupport = active?.state === "ACTIVE" && active.presentation_role === "MODERATOR" &&
    active.project_id.startsWith("ft-project-") && home.hasPermittedAction("CR-11.ticket.list.v1") &&
    context?.subject_id === session.subjectId && !home.lastError;
  const ownerSupport = !draftSelected && active?.state === "ACTIVE" &&
    active.presentation_role === "OWNER" && active.project_id.startsWith("ft-project-") &&
    context?.subject_id === session.subjectId && !home.lastError;
  const community = active?.state === "ACTIVE" && (participant || manage);
  const retry = (fn: () => void) => (
    <section className="at-box" role="alert">
      <h2>{copy.unavailable}</h2>
      <p>{copy.wait}</p>
      <button onClick={fn}>{copy.retry}</button>
    </section>
  );
  const brand = (
    <strong className="at-brand">
      <R3Icon name="logo" size={32} /> GENEZIS
    </strong>
  );
  if (!session.authenticated || !session.operatorUI) {
    const wait = session.loading && !session.lastError;
    const denied = session.lastError?.httpStatus === 403;
    const reopen = session.sessionExpiredNotice && session.bridgeInfo.isTelegram && !denied;
    return (
      <div className="atlas at-entry" data-mode="entry">
        {brand}
        <main>
          {wait ? (
            <p role="status">{copy.signingIn}</p>
          ) : session.bridgeInfo.isTelegram && session.logoutNotice ? (
            <section className="at-box" data-testid="telegram-logout">
              <h1>{session.logoutNotice === "confirmed" ? copy.signedOut : copy.unconfirmedExit}</h1>
              <p>{session.logoutNotice === "confirmed" ? copy.exitHint : copy.exitWarning}</p>
              {canCloseMiniApp() && <button onClick={closeMiniApp}>{copy.closeWindow}</button>}
            </section>
          ) : session.lastError?.maintenanceNotice ? (
            <section className="r4-card" role="status" data-testid="maintenance">
              <h1>{locale === "ru" ? "Технические работы" : "Maintenance"}</h1>
              <p style={{whiteSpace:"pre-wrap", overflowWrap:"anywhere"}}>{session.lastError.maintenanceNotice}</p>
              <p className="r4-hint">{locale === "ru" ? "Вход и работа с проектами временно недоступны. Проверьте доступ позже." :
                "Sign-in and projects are temporarily unavailable. Check again later."}</p>
              <button className="r4-primary" disabled={session.loading} onClick={() => void session.retryEntry()}>{copy.retry}</button>
            </section>
          ) : session.lastError?.code === "PLATFORM_CLOSED_TEST" ||
              session.lastError?.code === "PLATFORM_REGISTRATION_CLOSED" ? (
            <section className="at-box" role="status">
              <h1>{session.lastError.code === "PLATFORM_CLOSED_TEST"
                ? (locale === "ru" ? "Вход только по приглашению" : "Invitation required")
                : (locale === "ru" ? "Регистрация временно закрыта" : "Registration is temporarily closed")}</h1>
              {canCloseMiniApp() && <button onClick={closeMiniApp}>{copy.closeWindow}</button>}
            </section>
          ) : !session.runtimeEnvironment ||
            session.lastError?.httpStatus === 503 ? (
            retry(() =>
              session.runtimeEnvironment
                ? void session.retryEntry()
                : location.reload(),
            )
          ) : reopen ? (
            <section className="at-box" data-testid="telegram-reopen">
              <h1>{copy.expired}</h1>
              <p>{copy.reopen}</p>
              {canCloseMiniApp() && <button onClick={closeMiniApp}>{copy.closeWindow}</button>}
            </section>
          ) : (
            <section className="at-box">
              <h1>
                {denied
                  ? copy.denied
                  : session.sessionExpiredNotice
                    ? copy.expired
                    : copy.telegramLogin}
              </h1>
              <p>{denied ? copy.askOwner : copy.openBot}</p>
              <button
                disabled={session.loading}
                onClick={() => void session.retryEntry()}
              >
                {copy.signInAgain}
              </button>
            </section>
          )}
        </main>
      </div>
    );
  }
  if ((isHomeRoute(route) || kind === "entry") && canSwitch && !personal) {
    return <div className="atlas" data-mode="picker">
      <SpacePicker ru={locale === "ru"} user={() => enter(true)}
        admin={() => go({ kind: "platform" })} />
    </div>;
  }
  const ru = locale === "ru";
  const icons: Partial<Record<Link, string>> = {
    projects: "box", workspace: "box", team: "team", participants: "team", setup: "bot",
    support: "chat", forms: "log", analytics: "graph", rules: "bolt", settings: "set",
    entry: "home", community: "home", platform: "shield", protection: "shield",
    entryControl: "shield", queue: "log", profile: "user", plans: "box",
  };
  const link = (to: Link, label: string, primary = false, detail?: string, section?: "bots"|"groups"|"commands"|"journal") => {
    const onClick = () => {
      if (section) go({kind:"setup",section,links:section==="groups"});
      else if (to === "setup" && primary) {
        const groups = { kind: "setup", links: true } as const;
        go(groups);
      } else if (to === "support" && kind === "workspace") go({kind:"support", project:true});
      else if (to === "profile" && kind === "workspace") go({kind:"profile", project:true});
      else go({ kind: to } as AppRoute);
    };
    const icon = icons[to] ?? "log";
    if (kind !== "workspace" || !active)
      return <R3Row key={to} icon={icon} title={label} detail={detail} onClick={onClick} />;
    return <button key={section??to} type="button" className="r51-row" data-r85-link={section??to} onClick={onClick}>
      {section && section!=="bots" ? <R3Icon name={section==="groups"?"team":section==="commands"?"bolt":"log"} size={20}/> : workspacePaths[to] ? <svg width="20" height="20" viewBox="0 0 24 24" fill="none"
        stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
        <path d={workspacePaths[to]} />
      </svg> : <R3Icon name={to === "moderation" ? "shield" : icon} size={20} />}
      <span className="r51-row-copy">
        <span className="r51-title">{label}</span>
        {detail && <small className="r51-meta">{detail}</small>}
      </span>
      <R3Icon name="go" size={16} />
    </button>;
  };
  const tool = (route: Link) => {
    const item = serviceTools && tools.find(([to, , allowed]) => to === route && allowed);
    return item && link(item[0], item[1]);
  };
  const quick = tools.filter(([to, , allowed]) => allowed && serviceTools &&
    (to === "analytics" || to === "rules"));
  const ownWorkspace = manage && active?.state==="ACTIVE" && active.presentation_role==="OWNER" && active.project_id.startsWith("ft-project-");
  const automation = quick.some(([to]) => to === "rules");
  const main = isHomeRoute(route) || kind === "entry";
  const tab =
    main || kind === "platform"
      ? "entry"
      : kind === "support"
        ? "support"
        : ["profile", "settings", "plans"].includes(kind)
          ? "profile"
          : "projects";
  const unavailable = (
    <section className="at-box">
      <h1>{copy.restricted}</h1>
      {link("entry", copy.backHome)}
    </section>
  );
  const projects =
    context?.subject_id === session.subjectId ? context?.projects : null;
  // Personal drafts open through PersonalProjects. They have no community session yet.
  const available = projects?.filter((item) =>
    !item.project_id.startsWith("ft-project-") ||
    (item.state === "ACTIVE" && (kind !== "projects" || item.presentation_role !== "OWNER")));
  async function openWorkspace(project: NonNullable<typeof available>[number]) {
    if (opening.current || home.isOffline) return;
    const controller = new AbortController();
    const { signal } = controller;
    opening.current = controller;
    setOpeningProject(true);
    setOpenFailed(false);
    try {
      const { project_id, community_id } = project;
      // Only resume an already active personal project. Other roles use home scope.
      if (project_id.startsWith("ft-project-") && project.presentation_role === "OWNER") {
        const matches = (w: Workspace) => w.projects.some(p =>
          p.project_id === project_id && p.community_id === community_id && p.state === "ACTIVE");
        let w = await personalProjects({ op: "list" }, signal);
        if (signal.aborted || project.state !== "ACTIVE" || !matches(w)) throw Error();
        if (w.selected_project_id !== project_id) {
          const expected_version = w.version;
          w = await personalProjects({ op: "switch", project_id, expected_version }, signal);
          if (signal.aborted || w.version !== expected_version + 1 ||
              w.selected_project_id !== project_id || !matches(w)) throw Error();
        }
        const active = await personalProjects({ op: "activate", project_id, expected_version: w.version }, signal);
        if (active.version !== w.version || active.selected_project_id !== project_id || !matches(active) ||
            active.projects.find(p => p.project_id === project_id)?.project_session_linked === false) throw Error();
      }
      if (signal.aborted) return;
      await home.selectProject(project_id, community_id);
      if (!signal.aborted) go({ kind: "workspace" });
    } catch {
      if (!signal.aborted) setOpenFailed(true);
    } finally {
      if (opening.current === controller) {
        opening.current = null;
        setOpeningProject(false);
      }
    }
  }
  const openingStatus = openFailed ? <p role="alert">{locale === "ru"
    ? "Не удалось открыть проект. Повторите выбор или откройте его с личной главной."
    : "Could not open the project. Try again or open it from your personal home."}</p>
    : openingProject ? <p role="status">{locale === "ru" ? "Открываем проект…" : "Opening project…"}</p> : null;
  const projectButtons = (items: NonNullable<typeof available>) =>
        <div className="r51 r51-list r51-community-list">{openingStatus}{items.map((project) => (
          <button
            key={project.project_id}
            className="r51-row"
            disabled={home.isOffline || openingProject}
            onClick={() => void openWorkspace(project)}
          >
            <R3Icon name="team" />
            <span className="ft-community-name r51-row-copy">
              <bdi className="r51-title">{project.name}</bdi>
              <small className="r51-meta">{copy.openCommunity} · {t.roles[project.presentation_role]?.title}</small>
            </span>
            <span aria-hidden="true">›</span>
          </button>
        ))}</div>;
  const projectList = (
    <>
      {home.lastError ? (
        retry(() => void home.refreshHome())
      ) : available?.length ? (
        projectButtons(available)
      ) : (
        <p className="at-box">
          {home.viewState === "LOADING"
            ? copy.loadingProjects
            : home.homeContext
              ? copy.emptyProjects
              : copy.projectsError}
        </p>
      )}
    </>
  );
  let content = children;
  if (kind === "unknown" || kind === "unavailable") {
    const projectLink = route.kind === "unavailable" &&
      ["project_setup", "team_management", "onboarding_forms", "moderation_console"].includes(route.feature);
    content = (
      <section className="at-box">
        <h1>{projectLink ? (ru ? "Раздел открывается из проекта" : "Open this section from a project") : copy.missingPage}</h1>
        <p>{projectLink ? copy.openFromProject : copy.oldLink}</p>
        {projectLink ? link("projects", copy.goToProjects) : link("entry", copy.backHome)}
      </section>
    );
  } else if (kind === "platform") {
    content =
      !enteredPlatform ? (
        <p role="status">{copy.checkingAccess}</p>
      ) : canSwitch && platform.context ? (
        <Platform
          context={platform.context}
          refresh={platform.reload}
          leave={() => {
            enter(true);
            go({ kind: "entry" });
          }}
        />
      ) : platform.error ? (
        retry(platform.reload)
      ) : platform.context ? (
        unavailable
      ) : (
        <p role="status">{copy.checkingAccess}</p>
      );
  } else if (main && !platform.context && !platform.error)
    content = <p role="status">{copy.loadingSpaces}</p>;
  else if (main)
    content = (
      <>
        <PersonalProjects
          create={false}
          onDraftSelection={setDraftName}
          onActivated={home.selectProject}
          open={() => go({ kind: "create" })}
          list={() => go({ kind: "projects" })}
          shared={<section className="r4-section r4-invites">
            <ApplicantEntry key={JSON.stringify(["applicant", session.sessionKey, session.subjectId])} locale={locale} />
            <TeamInvitationEntry key={session.sessionKey} onAuthorityRefresh={home.refreshHome} />
          </section>}
          home={(workspace, invitations) => <R5Home workspace={workspace} actions={{
            project: active ? () => go({kind:"workspace"}) : undefined,
            create: () => go({kind:"create"}),
            moderation: serviceTools && tools.some(([to,,ok]) => to === "moderation" && ok) ? () => go({kind:"moderation"}) : undefined,
            rules: automation ? () => go({kind:"rules"}) : undefined,
            analytics: quick.some(([to]) => to === "analytics") ? () => go({kind:"analytics"}) : undefined,
            setup: manage ? () => go({kind:"setup"}) : undefined,
            support: () => go({kind:"support"}),
            queue: serviceTools && tools.some(([to,,ok]) => to === "queue" && ok) ? () => go({kind:"queue"}) : undefined,
            entryControl: serviceTools && tools.some(([to,,ok]) => to === "entryControl" && ok) ? () => go({kind:"entryControl"}) : undefined,
          }}>{invitations}</R5Home>}
        />
        {platform.error && (
          <section className="at-box" role="alert">
            <p>{copy.spacesError}</p>
            <button onClick={platform.reload}>{copy.refreshAccess}</button>
          </section>
        )}
        {home.lastError?.httpStatus === 503 &&
          retry(() => void home.refreshHome())}
      </>
    );
  else if (kind === "projects" || kind === "create")
    content = (
      <>
        {kind === "create" && <div className="r5-overview">
          <button className="r4-back r7-back" type="button" aria-label={copy.back} onClick={back}>‹</button>
          <R3Title title={copy.newProject} help={ru ? "Укажите название. Описание можно добавить позже." : "Enter a name. You can add a description later."} />
        </div>}
        <PersonalProjects
          key={kind + projectListVisit}
          onDraftDeleted={home.afterDraftDeleted}
          onRouteBack={kind === "projects" && r7Trail ? back : undefined}
          onDraftSelection={setDraftName}
          initial={entry?.kind === kind ? entry : null}
          onActivated={home.selectProject}
          resumeWizard={manage && active?.state === "ACTIVE" && returning &&
            returning.id === active.project_id && returning.community === active.community_id
            ? returning : null}
          managementLink={(id, communityId) =>
            manage && active?.state === "ACTIVE" &&
            active.project_id === id && active.community_id === communityId
              ? <button type="button" onClick={() => {
                  const marker = crypto.randomUUID();
                  window.history.replaceState({...window.history.state, ftWizard: marker}, "");
                  wizard.current = {marker, id, community: communityId};
                  go({kind: "workspace"});
                }}>{copy.manageProject}</button>
              : null
          }
          create={kind === "create"}
          open={() => go({ kind: "create" })}
          list={() => go({ kind: "projects" })}
          shared={
            available?.length ? (
              <>
                <h2>{ru ? "Сообщества" : "Communities"}</h2>
                {projectList}
              </>
            ) : null
          }
        />
      </>
    );
  else if (kind === "setup" && connectionTarget && home.viewState === "LOADING")
    content = <p role="status">{copy.checkingAccess}</p>;
  else if (kind === "setup" && active?.state === "ACTIVE" &&
    active.presentation_role === "OWNER" && active.project_id.startsWith("ft-project-"))
    content = (
      <PersonalProjects
        key={JSON.stringify([active.project_id, active.community_id])}
        setup={{project: active.project_id, community: active.community_id,
          section: route.kind==="setup"?route.section:undefined,
          resources: () => go({kind:"setup", links:true}),
          links: route.kind === "setup" && "links" in route && route.links === true,
          resume: connectionTarget === JSON.stringify([active.project_id, active.community_id]),
          heading: copy.projectSettings, advanced: copy.advancedSettings}}
        onActivated={(project, community) => {
          setConnectionTarget(JSON.stringify([project, community]));
          void home.selectProject(project, community);
        }}
        create={false}
        open={() => go({kind: "create"})}
        list={() => go({kind: "projects"})}
        shared={children}
      />
    );
  else if (kind === "workspace")
    content =
      home.viewState === "LOADING" ? (
        <p role="status">{copy.loadingCommunity}</p>
      ) : home.lastError ? (
        retry(() => void home.refreshHome())
      ) : active ? (
        <div className="r51 r51-workspace">
          <div className="r5-overview">
          <button type="button" className="r4-back r7-back" aria-label={copy.back} onClick={back}>‹</button>
          <R3Title title={manage ? copy.manageProject : copy.openCommunity} help={ru
            ? "Здесь собраны ресурсы и команда этого проекта. Выберите бота или группу, чтобы проверить их права. В каждом разделе доступны действия вашей роли."
            : "This workspace contains the resources and team for this project. Select a bot or group to review permissions. Available actions depend on your role."} />
          </div>
          <h2 style={{overflowWrap:"anywhere"}}>{active.name}</h2>
          {manage && active.state === "ACTIVE" && <WorkspaceSummary key={JSON.stringify([active.project_id,active.community_id])}
            project={active.project_id} community={active.community_id} ru={ru} setup={() => go({kind:"setup",links:true})}
            directions={ownWorkspace ? summary => {
              const item = (to:Link, title:string) => serviceTools && tools.some(([key,,ok])=>key===to&&ok) && link(to,title);
              const missing=ru?"Нет данных":"Unavailable";
              return <section className="r85-directions" data-testid="workspace-summary">
                <h3>{ru?"Обзор":"Overview"}</h3>
                <div className="r85-grid">
                  {link("setup",ru?"Боты":"Bots",false,summary?(ru?"Активно · ":"Active · ")+summary.active:missing,"bots")}
                  {link("setup",ru?"Группы":"Groups",false,summary?(ru?"С правами · ":"Verified · ")+summary.verified+"/"+summary.groups:missing,"groups")}
                  {canListPeople && link("participants",ru?"Участники":"Members")}
                  {item("moderation",ru?"Модерация":"Moderation")}
                  {link("setup",ru?"Команды бота":"Bot commands",false,summary?.commands ? (ru?"Включено · ":"Enabled · ")+summary.commands : missing,"commands")}
                  {item("queue",ru?"Заявки":"Applications")}
                  {item("protection",ru?"Защита":"Protection")}
                  {automation && link("rules",ru?"Автоматизация":"Automation")}
                  {(staffSupport || ownerSupport || support) && link("support",ru?"Поддержка проекта":"Project support")}
                  {item("analytics",ru?"Аналитика":"Analytics")}
                  {link("setup",ru?"Журнал":"History",false,ru?"Команды группы":"Group commands","journal")}
                  {link("setup",ru?"Настройки":"Settings")}
                  {link("profile",ru?"Лимиты проекта":"Project limits")}
                </div>
              </section>;
            } : undefined} />}
          <WorkspaceGroup title={ru ? "Подключения" : "Connections"} rows={[
            !ownWorkspace && manage && link("setup", ru ? "Боты и группы" : "Bots and groups", true),
          ]} />
          <WorkspaceGroup inline title={ru ? "Участники" : "Members"} rows={[
            !ownWorkspace && canListPeople && link("participants", ru ? "Список участников" : "Member list"),
            !ownWorkspace && tool("queue"),
            manage && canReadForm && link("forms", ru ? "Вступление" : "Joining", false,
              ru ? "Настройка правил и анкеты" : "Configure rules and application form"),
            tool("migration"),
          ]}>
            {manage && canReadForm && active.presentation_role === "OWNER" &&
              active.state === "ACTIVE" && active.project_id.startsWith("ft-project-") && (
              <>
                <InviteApplicant key={JSON.stringify([session.sessionKey, active.project_id])}
                  projectId={active.project_id} locale={locale} />
                {!tools.some(([to, , allowed]) => to === "queue" && allowed) &&
                  <>
                    <p className="text-sm" role="status">{locale === "ru"
                      ? "Вы можете приглашать участников, но у вас нет доступа к очереди заявок."
                      : "You can invite members but cannot view the application queue."}</p>
                    {session.subjectId && <LegacyAccess key={JSON.stringify([session.sessionKey, active.project_id])}
                      projectId={active.project_id} subjectId={session.subjectId} locale={locale}
                      onChanged={async () => { await home.refreshHome(); }} />}
                  </>}
              </>
            )}
          </WorkspaceGroup>
          {active.presentation_role === "OWNER" && active.state === "ACTIVE" &&
            active.project_id.startsWith("ft-project-") && session.subjectId &&
            !home.hasPermittedAction("detectors.read") && !home.hasPermittedAction("moderation.read") &&
            <LegacyAccess variant="safety" projectId={active.project_id} subjectId={session.subjectId}
              locale={locale} onChanged={async () => { await home.refreshHome(); }} />}
          <WorkspaceGroup title={ru ? "Управление" : "Management"} rows={[
            !ownWorkspace && automation && link("rules", ru ? "Автоматизация" : "Automation", false, ru ? "Команды и ответы" : "Commands and replies"),
            !ownWorkspace && tool("moderation"), tool("entryControl"), !ownWorkspace && tool("protection"),
          ]} />
          <WorkspaceGroup title={ru ? "Команда" : "Team"} rows={[
            manage && link("team", ru ? "Сотрудники и полномочия" : "Staff and permissions"),
            memberTeam && link("team", ru ? "Команда · просмотр" : "Team · view only"),
          ]}>
            {active.state === "ACTIVE" && active.project_id.startsWith("ft-project-") &&
              ["MEMBER", "MODERATOR", "ADMIN"].includes(active.presentation_role) &&
              session.subjectId && (
                <OwnerWorkspace key={JSON.stringify(["owner-workspace", session.sessionKey, active.project_id])}
                  tenant={active.project_id} actor={session.subjectId} name={active.name}
                  en={locale !== "ru"} onChanged={async () => { await home.refreshHome(); }} />
              )}
          </WorkspaceGroup>
          <WorkspaceGroup title={ru ? "Сообщество" : "Community"} rows={[
            community && link("community", copy.openCommunity),
            community && link("onboarding", copy.application),
            spaces && link("spaces", copy.spaces),
          ]} />
          <WorkspaceGroup title={ru ? "Информация" : "Information"} rows={[
            !ownWorkspace && active.state === "ACTIVE" && !draftSelected && link("profile", ru ? "Данные и лимиты проекта" : "Project data and limits"),
            !ownWorkspace && tool("analytics"),
            !ownWorkspace && (staffSupport || ownerSupport) && link("support", ru ? "Поддержка проекта" : "Project support"),
            !staffSupport && support && active?.state === "ACTIVE" && !draftSelected && <button type="button" className="r4-secondary" onClick={() => {
              requested.current = {projectId:active.project_id, communityId:active.community_id};
              go({kind:"support", project:true});
            }}>{ownerSupport ? (ru ? "Новое обращение" : "New ticket") : (ru ? "Поддержка проекта" : "Project support")}</button>,
            manage && diagnostics && link("diagnostics", copy.diagnostics),
          ]}>
            {ownerSupport && session.subjectId && <LegacyAccess variant="support"
              key={JSON.stringify(["support-access", session.sessionKey, active.project_id])}
              projectId={active.project_id} subjectId={session.subjectId} locale={locale}
              onChanged={async () => { await home.refreshHome(); }} />}
            {memberRead("CR-01.project.read.v1") && <MemberProjectCard
              key={JSON.stringify(["member-project", session.sessionKey, active.project_id])} project={active.project_id} ru={locale === "ru"} />}
            {personalMember && <button type="button" className="at-link" onClick={() => void home.refreshHome()}>
              {locale === "ru" ? "Обновить права в проекте" : "Refresh project access"}
            </button>}
            {serviceTools && (
              <details className="at-box">
                <summary>{copy.details}</summary>
                {children}
              </details>
            )}
          </WorkspaceGroup>
        </div>
      ) : draftSelected ? (
        <>
          <p role="status" style={{overflowWrap: "anywhere"}}>{copy.draft} · {draftName ?? project?.name}</p>
          {link("projects", copy.goToProjects)}
        </>
      ) : (
        projectList
      );
  else if (kind === "participants")
    content = home.viewState === "LOADING" ? <p role="status">{copy.loadingCommunity}</p>
      : active && canListPeople ? (
        <ParticipantsView tenantId={active.project_id} communityId={active.community_id}
          withObservations={active.presentation_role === "OWNER" && active.project_id.startsWith("ft-project-")}
          openConnection={() => {
            setConnectionTarget(JSON.stringify([active.project_id, active.community_id]));
            go({ kind: "setup" });
          }}
          sessionKey={session.sessionKey} locale={locale} />
      ) : unavailable;
  else if (kind === "onboarding" && personalMember && active && session.subjectId)
    content = (
      <section className="at-box stack-sm">
        <h1>{copy.application}</h1>
        <strong><bdi>{active.name}</bdi></strong>
        <ApplicantForm key={JSON.stringify([session.sessionKey, session.subjectId, active.project_id, active.community_id])}
          projectId={active.project_id} communityId={active.community_id} locale={locale} />
      </section>
    );
  else if ((kind === "community" || kind === "onboarding") && !community)
    content =
      home.viewState === "LOADING" ? (
        <p role="status">{copy.loadingCommunity}</p>
      ) : (
        <>
          <h1>{copy.chooseCommunity}</h1>
          <p>{copy.openProject}</p>
          {link("projects", copy.goToProjects)}
        </>
      );
  else if (route.kind === "profile" && route.project &&
    (!active || active.state !== "ACTIVE" || draftSelected || home.lastError)) content = unavailable;
  else if (route.kind === "profile" && !route.project)
    content = (
      <ProfileLevels key={session.sessionKey}
        identity={session.authenticated && session.sessionKey && session.subjectId && /^subj-tg-[1-9][0-9]{0,17}$/.test(session.subjectId)
          ? {subjectId:session.subjectId,sessionKey:session.sessionKey,telegramId:session.subjectId.slice(8)} : undefined}
        resume={false} menu={null}
        projectEntry={link("settings", ru ? "Личные настройки" : "Personal settings")}
        footer={<>
        <div className="r82-profile-actions">
        <button type="button" className="r7-profile-exit r82-exit"
          onClick={() => askExit(true)}>
          <span aria-hidden="true">×</span>
          <span>{copy.logout}</span>
        </button>
        <R7Hint ru={ru} title={copy.profile} detail={ru ? "В карточке аккаунта — ваши личные сведения. Данные и лимиты доступны внутри проекта. Язык и сеансы доступны в личных настройках в шапке." : "Open your account card for personal information. Project data and limits are in the workspace. Language and sessions are in Preferences above."} />
        </div>
        <SafeDialog open={confirmExit} title={ru ? "Выйти на этом устройстве?" : "Sign out on this device?"}
          onClose={() => askExit(false)} testId="profile-exit">
          <p>{ru ? "Текущий сеанс GENEZIS завершится. Несохранённые изменения будут потеряны. На других устройствах вход сохранится." :
            "This GENEZIS session will end. Unsaved changes will be lost. Other sessions will stay signed in."}</p>
          <button type="button" className="r4-danger" onClick={() => {
            askExit(false); discardDrafts(); logout();
          }}>{copy.logout}</button>
        </SafeDialog>
        </>}>{null}</ProfileLevels>
    );
  else if (kind === "profile")
    content = (
      <ProfileLevels projectOnly key={JSON.stringify([active?.project_id,active?.community_id,profile])}
        project={profile && active?.state === "ACTIVE" ? active.name : undefined}
        resume={!!profile && !!active && resumeTarget === JSON.stringify([active.project_id, active.community_id])}
        menu={<button type="button" data-r4-back className="r4-back r7-back" aria-label={copy.back} onClick={back}>‹</button>}
        projectEntry={!profile && active?.state === "ACTIVE" && active.presentation_role === "OWNER" &&
          active.project_id.startsWith("ft-project-") && (
            <PersonalProjects key={active.project_id} create={false} shared={null}
              onDraftSelection={setDraftName}
              resumeProfile={{project: active.project_id, community: active.community_id}}
              onActivated={(project, community) => {
                setResumeTarget(JSON.stringify([project, community]));
                void home.selectProject(project, community);
              }}
              open={() => go({kind:"create"})} list={() => go({kind:"projects"})} />
        )}
        comparePlans={plans ? link("plans", ru ? "Сравнить тарифы" : "Compare plans") : undefined}
        footer={null}>
        {children}
      </ProfileLevels>
    );
  else if (route.kind === "support" && !route.project && session.subjectId) {
    const platformInfo = platform.context?.subject_id === session.subjectId ? platform.context : undefined;
    content = <PlatformHelp key={session.sessionKey} subjectId={session.subjectId} ru={ru}
      faq={<ProjectFAQ contacts={platformInfo?.support_contacts}
        zone={supportZone(undefined, platformInfo?.support_default_timezone)} />} />;
  }
  else if (kind === "support" && staffSupport && active && session.subjectId)
    content = <>
      <h1>{copy.support}</h1>
      <p>{active.name}</p>
      <StaffQueue key={JSON.stringify([session.sessionKey, active.project_id, active.community_id])}
        tenant={active.project_id} community={active.community_id} locale={locale}
        disabled={home.isOffline} viewer={session.subjectId} />
    </>;
  else if (kind === "support" && ownerSupport && active)
    content = (
      <PersonalProjects key={JSON.stringify(["support", session.sessionKey, active.project_id, active.community_id])}
        create={false} shared={children}
        resumeProfile={{project: active.project_id, community: active.community_id, destination: "support"}}
        onActivated={(project, community) => void home.selectProject(project, community)}
        open={() => go({kind:"create"})} list={() => go({kind:"projects"})} />
    );
  else if (
    kind === "support" &&
    (draftSelected || !support) &&
    !(
      active?.presentation_role === "OWNER" &&
      active.project_id.startsWith("ft-project-")
    )
  )
    content = (
      <PersonalHelp
        contacts={platform.context?.subject_id === session.subjectId ? platform.context?.support_contacts : undefined}
        defaultTimezone={platform.context?.subject_id === session.subjectId ? platform.context?.support_default_timezone : undefined}
        openProjects={() => go({ kind: "projects" })}
        retry={home.lastError ? () => void home.refreshHome() : undefined}
      />
    );
  else if (
    kind === "bootstrap" ||
    (kind === "spaces" && !spaces) ||
    (kind === "team" && !manage && !memberTeam) ||
    (["setup", "forms", "diagnostics"].includes(kind) && !manage) ||
    (kind === "diagnostics" && !diagnostics) ||
    (kind === "forms" && !canReadForm) ||
    tools.some(
      ([to, , allowed]) => to === kind && (!serviceTools || !allowed),
    ) ||
    (kind === "plans" && !plans)
  )
    content = unavailable;
  else if (kind === "migration" && active?.state === "ACTIVE" &&
    active.presentation_role === "OWNER" && active.project_id.startsWith("ft-project-") && session.subjectId)
    content = <PersonalGroupPicker key={JSON.stringify([session.sessionKey, active.project_id, active.community_id])}
      tenant={active.project_id} community={active.community_id} locale={locale} subjectId={session.subjectId} />;
  else if (kind === "entryControl")
    content = <ProjectEntryControl
      openProjects={() => go({ kind: "projects" })}
      openConnection={(project, community) => {
        setConnectionTarget(JSON.stringify([project, community]));
        go({ kind: "setup" });
        void home.selectProject(project, community);
      }}
    />;
  return (
    <div className="atlas" data-mode={kind === "platform" ? "admin" : "user"}
      data-lite={prefs.view.lite}>
      <header>
        <button type="button" className="r3-brand" aria-label={kind === "platform" ? copy.refreshAccess : "GENEZIS · " + copy.home}
          onClick={() => {
            if (kind !== "platform") { enter(true); go({ kind: "entry" }); }
            else platform.reload();
          }}>
          <R3Icon name="logo" size={26} />
          <span>GENEZIS<em>{kind === "platform" ? "ADMIN" : "USER"}</em></span>
        </button>
        {session.subjectId && (kind !== "platform" || (enteredPlatform && canSwitch &&
          platform.context?.subject_id === session.subjectId && platform.context.rights.includes("registry.read"))) &&
          <NoticeBell key={"notices-"+kind} subject={session.subjectId} admin={kind === "platform"} ru={ru}
            related={(source, project, id) => {
              const access = platform.context;
              if (!canSwitch || kind !== "platform" || !access?.rights.includes("registry.read")) return null;
              const audit = access.rights.includes("audit.read");
              if (source === "ticket_history" && access.support_available === true)
                return <Related audit={audit} target={{ kind: "ticket", project, id }} />;
              return source === "failed_operations" && audit
                ? <Related audit target={{ kind: "operation", project, id }} /> : null;
            }}
            onProject={(workspace, id) => {
              const selected = workspace.projects.find(p => p.project_id === id);
              if (!selected || kind === "platform") return;
              // Reorder only the authorized list. Selection and activation remain server operations.
              setEntry({ kind: "projects", details: false, workspace: {
                ...workspace, projects: [selected, ...workspace.projects.filter(p => p !== selected)],
              }});
              setProjectListVisit(n => n + 1);
              if (kind !== "projects") go({ kind: "projects" });
            }} />}
        <PersonalOptions ru={locale === "ru"} prefs={prefs} admin={kind === "platform"}
          switchSpace={canSwitch ? () => {
            enter(true);
            go({ kind: kind === "platform" ? "entry" : "platform" });
          } : undefined}
          settings={kind === "platform" ? undefined : () => go({ kind: "settings" })} />
        <R82ScrollTop key={"scroll-"+kind} ru={ru} />
      </header>
      <main id="main-content" key={kind} data-r82-page={kind}>
        {!main && !["platform", "profile", "projects", "create", "support", "analytics"].includes(kind) && !(kind === "workspace" && active) && (
          <R82RouteBack label={copy.back} onBack={back} />
        )}
        {r7Trail && kind === "support" && !requested.current && (
          <R82RouteBack label={copy.back} onBack={back} />
        )}
        <AppearanceContext.Provider value={prefs}>
          <ComposeTarget.Provider value={route.kind === "support" && route.project && requested.current ? {...requested.current, onCancel:back} : undefined}>
            {content}
          </ComposeTarget.Provider>
        </AppearanceContext.Provider>
      </main>
      {kind !== "platform" && <nav aria-label={copy.navigation}>
        {tabs.map(([id, label, d]) => (
          <button
            key={id}
            aria-current={tab === id ? "page" : undefined}
            onClick={() => {
              if (id === "entry") enter(true);
              if (id === "projects" && kind === "projects") {
                // A detail and its list share the same URL. Reopen the list
                // without adding an identical browser history entry.
                setProjectListVisit(n => n + 1);
                window.scrollTo({top: 0, behavior: "instant"});
                return;
              }
              go({ kind: id });
            }}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path d={d} />
            </svg>
            {copy[label]}
          </button>
        ))}
      </nav>}
    </div>
  );
}
