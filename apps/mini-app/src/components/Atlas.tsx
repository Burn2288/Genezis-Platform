import { observeSession } from "../api/sessionBoundary";
import { discardDrafts } from "./sessionDraft";
import { Platform, usePlatform } from "./Platform";
import { useRef, useLayoutEffect, useState, type ReactNode } from "react";
import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";
import { PersonalHelp } from "./PersonalHelp";
import { PersonalProjects, type ProjectEntry } from "./PersonalProjects";
import { isHomeRoute, type AppRoute } from "../router";

import "../styles/atlas.css";

const tabs = [
  ["entry", "Главная", "M3 10 12 3 21 10V21H15V14H9V21H3Z"],
  [
    "projects",
    "Проекты",
    "M2 6Q2 4 4 4H9L12 7H20Q22 7 22 9V18Q22 20 20 20H4Q2 20 2 18Z",
  ],
  [
    "support",
    "Поддержка",
    "M3 14V12A9 9 0 0 1 21 12V17Q21 21 15 21H12M3 12H7V18H5Q3 18 3 16ZM21 12H17V18H20",
  ],
  [
    "profile",
    "Профиль",
    "M16 7A4 4 0 1 1 8 7A4 4 0 1 1 16 7M4 21Q4 14 12 14T20 21",
  ],
] as const;
type Link = Exclude<AppRoute["kind"], "unavailable" | "unknown">;
type Props = {
  route: AppRoute;
  go: (route: AppRoute) => void;
  back: () => void;
  logout: () => void;
  support: boolean;
  profile: boolean;
  plans: boolean;
  tools: [Link, string, boolean][];
  children: ReactNode;
};

export function Atlas(props: Props) {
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
      if (blocked && generation === failures.current) await home.refreshHome();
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
        <div className="atlas at-entry">
          <main>
            {checking ? (
              <p role="status">Проверяем сессию…</p>
            ) : (
              <section className="at-box" role="alert">
                <h1>Сервис временно недоступен</h1>
                <p>
                  Проверьте сессию, чтобы продолжить. Если вы отправляли
                  изменения, проверьте результат перед повторной отправкой.
                </p>
                <button
                  disabled={session.loading}
                  onClick={() => void verify()}
                >
                  Повторить попытку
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
  const session = useSession(),
    home = useHome();
  const platform = usePlatform();
  const [personal, enter] = useState(false);
  const kind = route.kind;
  useLayoutEffect(() => {
    // A new screen should not inherit the scroll offset of a long form.
    window.scrollTo({ top: 0, left: 0, behavior: "instant" });
  }, [kind]);
  // Atlas is keyed by subject and session. Consume a snapshot only on the
  // immediate navigation, never when returning via browser history.
  const [entry, setEntry] = useState<ProjectEntry | null>(null);
  useLayoutEffect(() => {
    if (entry) setEntry(null);
  }, [entry]);
  const context = home.homeContext;
  const project = home.activeProject;
  const active =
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
  const diagnostics = manage && context?.diagnostics_permitted === true;
  const spaces = active && home.hasPermittedAction("space.list");
  const community = active?.state === "ACTIVE" && (participant || manage);
  const retry = (fn: () => void) => (
    <section className="at-box" role="alert">
      <h2>Сервис временно недоступен</h2>
      <p>Подождите немного и попробуйте ещё раз.</p>
      <button onClick={fn}>Повторить попытку</button>
    </section>
  );
  const brand = (
    <strong className="at-brand">
      <span aria-hidden="true">◈</span> GENEZIS
    </strong>
  );
  if (!session.authenticated || !session.operatorUI) {
    const wait = session.loading && !session.lastError;
    const denied = session.lastError?.httpStatus === 403;
    return (
      <div className="atlas at-entry">
        {brand}
        <main>
          {wait ? (
            <p role="status">Входим в аккаунт…</p>
          ) : !session.runtimeEnvironment ||
            session.lastError?.httpStatus === 503 ? (
            retry(() =>
              session.runtimeEnvironment
                ? void session.retryEntry()
                : location.reload(),
            )
          ) : (
            <section className="at-box">
              <h1>
                {denied
                  ? "Нет доступа"
                  : session.sessionExpiredNotice
                    ? "Сессия истекла"
                    : "Вход через Telegram"}
              </h1>
              <p>
                {denied
                  ? "Уточните у владельца, какой аккаунт добавлен в список доступа."
                  : "Откройте приложение в @GenezisPlatformBot. Вход выполнится автоматически."}
              </p>
              <button
                disabled={session.loading}
                onClick={() => void session.retryEntry()}
              >
                Войти снова
              </button>
            </section>
          )}
        </main>
      </div>
    );
  }
  const link = (to: Link, label: string) => (
    <button
      className="at-link"
      key={to}
      onClick={() => go({ kind: to } as AppRoute)}
    >
      {label}
      <span aria-hidden="true">›</span>
    </button>
  );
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
    <p className="at-box">Раздел пока недоступен для вашего аккаунта.</p>
  );
  const projects =
    context?.subject_id === session.subjectId ? context?.projects : null;
  const projectList = (
    <>
      {home.lastError ? (
        retry(() => void home.refreshHome())
      ) : projects?.length ? (
        projects.map((project) => (
          <button
            key={project.project_id}
            className="at-link"
            disabled={home.isOffline}
            onClick={async () => {
              await home.selectProject(
                project.project_id,
                project.community_id,
              );
              go({ kind: "workspace" });
            }}
          >
            {project.name}
            <span aria-hidden="true">›</span>
          </button>
        ))
      ) : (
        <p className="at-box">
          {home.viewState === "LOADING"
            ? "Загружаем проекты…"
            : home.homeContext
              ? "В списке пока нет проектов."
              : "Не удалось получить список проектов."}
        </p>
      )}
    </>
  );
  let content = children;
  if (kind === "platform") {
    content =
      platform.allowed && platform.context ? (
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
        <p role="status">Проверяем доступ…</p>
      );
  } else if (main && platform.allowed && !personal) {
    content = (
      <>
        <h1>Выберите пространство</h1>
        <p>Переключиться можно с главной страницы.</p>
        <button className="at-link" onClick={() => enter(true)}>
          Личное пространство <span aria-hidden="true">›</span>
        </button>
        {link(
          "platform",
          platform.context?.global_owner
            ? "Платформа владельца"
            : "Платформа администратора",
        )}
        {projects
          ?.filter((p) =>
            platform.context?.spaces.some(
              (s) => s.kind === "project" && s.project_id === p.project_id,
            ),
          )
          .map((p) => (
            <button
              className="at-link"
              key={p.project_id}
              onClick={async () => {
                await home.selectProject(p.project_id, p.community_id);
                go({ kind: "workspace" });
              }}
            >
              {p.name}
              <span aria-hidden="true">›</span>
            </button>
          ))}
      </>
    );
  } else if (main && !platform.context && !platform.error)
    content = <p role="status">Загружаем пространства…</p>;
  else if (main)
    content = (
      <>
        <h1>Главная</h1>
        {community && participant && link("workspace", active.name)}
        <PersonalProjects
          create={false}
          onActivated={home.selectProject}
          open={() => go({ kind: "create" })}
          list={() => go({ kind: "projects" })}
          shared={null}
          home={(next) => {
            setEntry(next);
            go({ kind: next.kind });
          }}
        />
        {platform.allowed && link("platform", "Управление платформой")}
        {platform.error && (
          <section className="at-box" role="alert">
            <p>Не удалось загрузить доступные пространства.</p>
            <button onClick={platform.reload}>Обновить доступ</button>
          </section>
        )}
        {home.lastError?.httpStatus === 503 &&
          retry(() => void home.refreshHome())}
      </>
    );
  else if (kind === "projects" || kind === "create")
    content = (
      <>
        <h1>{kind === "create" ? "Новый проект" : "Проекты"}</h1>
        <PersonalProjects
          key={kind}
          initial={entry?.kind === kind ? entry : null}
          onActivated={home.selectProject}
          create={kind === "create"}
          open={() => go({ kind: "create" })}
          list={() => go({ kind: "projects" })}
          shared={
            projects?.length ? (
              <>
                <h2>Доступные сообщества</h2>
                {projectList}
              </>
            ) : null
          }
        />
      </>
    );
  else if (kind === "workspace")
    content =
      home.viewState === "LOADING" ? (
        <p role="status">Загружаем сообщество…</p>
      ) : home.lastError ? (
        retry(() => void home.refreshHome())
      ) : active ? (
        <>
          <h1>{active.name}</h1>
          {community && link("community", "Сообщество")}
          {community && link("onboarding", "Анкета")}
          {spaces && link("spaces", "Пространства")}
          {manage && (
            <>
              <h2>Управление</h2>
              {link("setup", "Настройки проекта")}
              {link("team", "Команда")}
              {canReadForm && link("forms", "Формы")}
              {diagnostics && link("diagnostics", "Проверка проекта")}
            </>
          )}
          {serviceTools &&
            tools.map(([to, label, allowed]) => allowed && link(to, label))}
          {serviceTools && (
            <details className="at-box">
              <summary>Подробнее о проекте</summary>
              {children}
            </details>
          )}
        </>
      ) : (
        projectList
      );
  else if ((kind === "community" || kind === "onboarding") && !community)
    content =
      home.viewState === "LOADING" ? (
        <p role="status">Загружаем сообщество…</p>
      ) : (
        <>
          <h1>Выберите сообщество</h1>
          <p>Откройте доступный проект, чтобы перейти к анкете.</p>
          {link("projects", "К проектам")}
        </>
      );
  else if (kind === "profile")
    content = (
      <>
        <h1>Профиль</h1>
        <p className="at-box">Вы вошли через Telegram.</p>
        <h2>Ваши пространства</h2>
        <button
          className="at-link"
          onClick={() => {
            enter(true);
            go({ kind: "entry" });
          }}
        >
          Личное пространство <span aria-hidden="true">›</span>
        </button>
        {link("projects", "Мои проекты")}
        {active && link("workspace", active.name)}
        {platform.allowed &&
          link(
            "platform",
            platform.context?.global_owner
              ? "Платформа владельца"
              : "Платформа администратора",
          )}
        <h2>Аккаунт</h2>
        {link("settings", "Настройки")}
        {plans && link("plans", "Тарифы")}
        {profile && children}
        <button
          className="at-link"
          onClick={() => {
            discardDrafts();
            logout();
          }}
        >
          Выйти
        </button>
      </>
    );
  else if (kind === "support" && !support &&
    !(active?.presentation_role === "OWNER" && active.project_id.startsWith("ft-project-")))
    content = (
      <PersonalHelp
        openProjects={() => go({ kind: "projects" })}
        retry={home.lastError ? () => void home.refreshHome() : undefined}
      />
    );
  else if (
    kind === "bootstrap" ||
    (kind === "spaces" && !spaces) ||
    (["setup", "team", "forms", "diagnostics"].includes(kind) && !manage) ||
    (kind === "diagnostics" && !diagnostics) ||
    (kind === "forms" && !canReadForm) ||
    tools.some(
      ([to, , allowed]) => to === kind && (!serviceTools || !allowed),
    ) ||
    (kind === "plans" && !plans)
  )
    content = unavailable;
  return (
    <div className="atlas">
      <header>
        {!main && (
          <button className="at-back" aria-label="Назад" onClick={back}>
            ←
          </button>
        )}
        {brand}
      </header>
      <main id="main-content" key={kind}>
        {content}
      </main>
      <nav aria-label="Основные разделы">
        {tabs.map(([id, label, d]) => (
          <button
            key={id}
            aria-current={tab === id ? "page" : undefined}
            onClick={() => {
              if (id === "entry") enter(true);
              go({ kind: id });
            }}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path d={d} />
            </svg>
            {label}
          </button>
        ))}
      </nav>
    </div>
  );
}
