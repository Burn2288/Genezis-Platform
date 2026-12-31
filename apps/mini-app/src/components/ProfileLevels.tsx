import { createContext, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { R3Row } from "./R3";
import { SafeDialog } from "./SafeDialog";
import { useSession } from "../state/sessionContext";
import { R7ProfileIdentity, type R7Identity, type R7OwnProfile } from "./R7ProfileIdentity";
import { useI18n } from "../i18n";

const names = {
  menu: ["Профиль", "Profile"],
  data: ["Данные проекта", "Project details"],
  plan: ["Лимиты проекта", "Project limits"],
  edit: ["Мой профиль в проекте", "My project profile"],
  visibility: ["Видимость и публикация", "Visibility and sharing"],
  public: ["Публичный вид", "Public view"],
  handle: ["Имя в проекте", "Project username"],
  remove: ["Удаление профиля", "Delete profile"],
  export: ["Экспорт моих данных проекта", "Export my project data"],
  security: ["Подтверждение действий в проекте", "Project confirmations"],
  review: ["Мои имена в проекте", "My username status"],
};
export type ProfilePage = keyof typeof names;
export const ProfileLevel = createContext<{
  page: ProfilePage;
  open: (page: ProfilePage) => void;
  title: (page: ProfilePage) => string;
  reportOwn?: (profile: R7OwnProfile | null) => void;
}>({ page:"data", open:() => {}, title: key => names[key][0] });

export function ProfileLevels(props: Parameters<typeof ScopedProfileLevels>[0]) {
  const session = useSession();
  return <ScopedProfileLevels
    key={JSON.stringify([session.authenticated, session.sessionKey, session.subjectId])}
    {...props}
  />;
}

function ScopedProfileLevels({ projectOnly, children, menu, footer, project, resume, identity, privacyPolicyUrl, projectEntry, comparePlans }: {
  children: ReactNode; menu: ReactNode; footer: ReactNode; project?: string; resume: boolean;
  projectOnly?: boolean;
  identity?: R7Identity;
  privacyPolicyUrl?: string;
  projectEntry?: ReactNode;
  comparePlans?: ReactNode;
}) {
  const ru = useI18n().locale === "ru";
  const [page, set] = useState<ProfilePage>(resume ? "data" : "menu");
  const session = useSession();
  const [own, reportOwn] = useState<R7OwnProfile | null>(null);
  const [accountOpen, showAccount] = useState(false);
  const trusted = session.authenticated && session.sessionKey && session.subjectId &&
    identity?.sessionKey === session.sessionKey && identity.subjectId === session.subjectId
    ? identity : undefined;
  const card = {
    ru, own: project && session.authenticated ? own : null,
    identity: trusted, privacyPolicyUrl,
  };
  const history = useRef<{ node: HTMLElement | null; y: number }[]>([]);
  const restoring = useRef(false);
  const heading = useRef<HTMLHeadingElement>(null);
  const title = (key: ProfilePage) => names[key][ru ? 0 : 1];
  function open(next: ProfilePage) {
    history.current.push({node: document.activeElement instanceof HTMLElement ? document.activeElement : null, y: window.scrollY});
    set(next);
  }
  useLayoutEffect(() => {
    if (restoring.current) {
      restoring.current = false;
      const saved = history.current.pop();
      const trigger = saved?.node;
      if (trigger?.isConnected && !trigger.matches(":disabled") && !trigger.closest("[hidden]")) {
        trigger.focus({preventScroll:true});
      } else if (page !== "menu") {
        heading.current?.focus({preventScroll:true});
      }
      window.scrollTo({top:saved?.y ?? 0,behavior:"instant"});
    } else if (page !== "menu") {
      window.scrollTo({top:0,behavior:"instant"});
      heading.current?.focus({preventScroll:true});
    }
  }, [page]);
  const parent = page === "data" || page === "plan" ? "menu" : "data";
  return <ProfileLevel.Provider value={{page,open,title,reportOwn}}>
    <div hidden={page !== "menu"} className="r4-section">
      {menu}
      {!projectOnly && <>
      <R7ProfileIdentity {...card} onOpen={() => showAccount(true)} />
      <SafeDialog open={accountOpen && page === "menu"}
        title={ru ? "Мой аккаунт" : "My account"}
        onClose={() => showAccount(false)} testId="r71-account">
        <R7ProfileIdentity {...card} />
      </SafeDialog>
      </>}
      {projectEntry && <div className="r71-project-entry">{projectEntry}</div>}
      {project ? <section className="r6-stack r71-profile-project"
        aria-label={ru ? "Выбранный проект" : "Selected project"}>
        <h2><span>{ru ? "Проект" : "Project"} · </span><bdi>{project}</bdi></h2>
        <div className="r6-list">
          <R3Row icon="user" title={title("data")} onClick={() => open("data")} />
          <R3Row icon="graph" title={title("plan")} onClick={() => open("plan")} />
          {comparePlans}
        </div>
      </section> : comparePlans && <div className="r6-list">{comparePlans}</div>}
      {footer}
    </div>
    <section hidden={page === "menu"} data-r4-level={page === "menu" ? undefined : page} className="r4-section r4-profile">
      <button className="r4-back r7-back" aria-label={ru?"Назад":"Back"} type="button" data-r4-back onClick={() => {
        restoring.current = true;
        set(parent);
      }}>‹</button>
      <h1 tabIndex={-1} ref={heading}>{title(page)}</h1>
      {project && page !== "plan" && <span className="r6-meta">
        {ru ? "Проект · " : "Project · "}<bdi>{project}</bdi>
      </span>}
      {project && children}
    </section>
  </ProfileLevel.Provider>;
}
