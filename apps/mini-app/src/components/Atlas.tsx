import { Platform, usePlatform } from "./Platform";
import { useState, type ReactNode } from "react";
import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";
import { createProject } from "../api/management";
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

function ProjectForm({ done }: { done: () => void }) {
  const home = useHome();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [created, setCreated] = useState(false);
  if (created)
    return (
      <section className="at-box">
        <h2>Проект создан</h2>
        <p>Теперь можно настроить сообщество.</p>
        <button onClick={done}>К проектам</button>
      </section>
    );
  return (
    <form
      className="at-box"
      onSubmit={async (e) => {
        e.preventDefault();
        const name = String(
          new FormData(e.currentTarget).get("name") ?? "",
        ).trim();
        if (!name || busy) return setError("Введите название проекта.");
        setBusy(true);
        setError("");
        try {
          await createProject({ name });
          setCreated(true);
          void home.refreshHome();
        } catch {
          setError(
            "Не удалось подтвердить создание. Проверьте список проектов перед повторной попыткой.",
          );
        } finally {
          setBusy(false);
        }
      }}
    >
      <label>
        Название проекта
        <input
          autoComplete="off"
          required
          maxLength={120}
          name="name"
          placeholder="Например, Книжный клуб"
        />
      </label>
      <p>Выберите название, которое узнает ваша команда.</p>
      <button disabled={busy}>{busy ? "Создаём…" : "Создать проект"}</button>
      {error && <p role="alert">{error}</p>}
    </form>
  );
}

export function Atlas({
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
  const active = home.activeProject;
  const canCreate =
    session.sessionOwner || home.hasPermittedAction("CR-01.project.create.v1");
  const manage =
    active && ["OWNER", "ADMIN"].includes(active.presentation_role);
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
            retry(() => location.reload())
          ) : (
            <section className="at-box">
              <h1>{denied ? "Нет доступа" : "Вход через Telegram"}</h1>
              <p>
                {denied
                  ? "Уточните у владельца, какой аккаунт добавлен в список доступа."
                  : "Откройте приложение в @GenezisPlatformBot. Вход выполнится автоматически."}
              </p>
              <button onClick={() => location.reload()}>Войти снова</button>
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
  const projectList = (
    <>
      {home.lastError ? (
        retry(() => void home.refreshHome())
      ) : home.homeContext?.projects.length ? (
        home.homeContext.projects.map((project) => (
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
        {home.homeContext?.projects
          .filter((p) =>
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
        <section className="at-hero">
          <h2>{canCreate ? "Ваше сообщество" : "Ваши проекты"}</h2>
          <p>
            {canCreate
              ? "Сначала дайте проекту название. Чаты и команду можно добавить позже."
              : "Откройте список доступных вам сообществ."}
          </p>
          <button
            onClick={() => go({ kind: canCreate ? "create" : "projects" })}
          >
            {canCreate ? "＋ Создать проект" : "Открыть проекты"}
          </button>
        </section>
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
  else if (kind === "projects")
    content = (
      <>
        <h1>Проекты</h1>
        {canCreate && (
          <button onClick={() => go({ kind: "create" })}>
            ＋ Создать проект
          </button>
        )}
        {projectList}
      </>
    );
  else if (kind === "create")
    content = (
      <>
        <h1>Новый проект</h1>
        {canCreate ? (
          <ProjectForm done={() => go({ kind: "projects" })} />
        ) : (
          unavailable
        )}
      </>
    );
  else if (kind === "workspace")
    content = home.lastError ? (
      retry(() => void home.refreshHome())
    ) : active ? (
      <>
        <h1>{active.name}</h1>
        {link("spaces", "Пространства")}
        {manage && (
          <>
            <h2>Управление</h2>
            {link("setup", "Настройки проекта")}
            {link("team", "Команда")}
            {link("community", "Сообщество")}
            {link("forms", "Формы")}
            {link("onboarding", "Анкета")}
            {link("diagnostics", "Проверка проекта")}
          </>
        )}
        {tools.map(([to, label, allowed]) => allowed && link(to, label))}
        <details className="at-box">
          <summary>Подробнее о проекте</summary>
          {children}
        </details>
      </>
    ) : (
      projectList
    );
  else if (kind === "profile")
    content = (
      <>
        <h1>Профиль</h1>
        {link("settings", "Настройки")}
        {plans && link("plans", "Тарифы")}
        {profile && children}
        <button className="at-link" onClick={logout}>
          Выйти
        </button>
      </>
    );
  else if (kind === "support" && !support)
    content = (
      <>
        <h1>Поддержка</h1>
        {home.lastError ? retry(() => void home.refreshHome()) : unavailable}
      </>
    );
  else if (
    kind === "bootstrap" ||
    (kind === "spaces" && !active) ||
    ([
      "setup",
      "team",
      "community",
      "forms",
      "onboarding",
      "diagnostics",
    ].includes(kind) &&
      !manage) ||
    tools.some(([to, , allowed]) => to === kind && !allowed) ||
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
