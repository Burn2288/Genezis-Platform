import { createContext, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { R3Row } from "./R3";
import { useI18n } from "../i18n";

const names = {
  menu: ["Профиль", "Profile"],
  data: ["Мои данные", "My data"],
  plan: ["Тариф и лимиты", "Plan and limits"],
  edit: ["Данные профиля", "Profile details"],
  visibility: ["Видимость и публикация", "Visibility and sharing"],
  public: ["Публичный вид", "Public view"],
  handle: ["Имя пользователя", "Username"],
  remove: ["Удаление профиля", "Delete profile"],
  export: ["Экспорт данных", "Export data"],
  security: ["Подтверждение действий", "Action confirmation"],
  review: ["Статус моих имён", "My username status"],
};
export type ProfilePage = keyof typeof names;
export const ProfileLevel = createContext<{
  page: ProfilePage;
  open: (page: ProfilePage) => void;
  title: (page: ProfilePage) => string;
}>({ page:"data", open:() => {}, title: key => names[key][0] });

export function ProfileLevels({ children, menu, footer, project, resume }: {
  children: ReactNode; menu: ReactNode; footer: ReactNode; project?: string; resume: boolean;
}) {
  const ru = useI18n().locale === "ru";
  const [page, set] = useState<ProfilePage>(resume ? "data" : "menu");
  const [opened, mount] = useState(resume);
  const history = useRef<{ node: HTMLElement | null; y: number }[]>([]);
  const restoring = useRef(false);
  const heading = useRef<HTMLHeadingElement>(null);
  const title = (key: ProfilePage) => names[key][ru ? 0 : 1];
  function open(next: ProfilePage) {
    history.current.push({node: document.activeElement instanceof HTMLElement ? document.activeElement : null, y: window.scrollY});
    mount(true);
    set(next);
  }
  useLayoutEffect(() => {
    if (restoring.current) {
      restoring.current = false;
      const saved = history.current.pop();
      saved?.node?.focus({preventScroll:true});
      window.scrollTo({top:saved?.y ?? 0,behavior:"instant"});
    } else if (page !== "menu") {
      window.scrollTo({top:0,behavior:"instant"});
      heading.current?.focus({preventScroll:true});
    }
  }, [page]);
  const parent = page === "data" || page === "plan" ? "menu" : "data";
  return <ProfileLevel.Provider value={{page,open,title}}>
    <div hidden={page !== "menu"} className="r4-section">
      {menu}
      {project && <div className="r6-stack">
        <span className="r6-meta">{ru ? "Проект · " : "Project · "}<bdi>{project}</bdi></span>
        <div className="r6-list">
          <R3Row icon="user" title={title("data")} onClick={() => open("data")} />
          <R3Row icon="graph" title={title("plan")} onClick={() => open("plan")} />
        </div>
      </div>}
      {footer}
    </div>
    {opened && project && <section hidden={page === "menu"} data-r4-level={page} className="r4-section r4-profile">
      <button className="r4-back" type="button" data-r4-back onClick={() => {
        restoring.current = true;
        set(parent);
      }}>← {title(parent)}</button>
      <h1 tabIndex={-1} ref={heading}>{title(page)}</h1>
      <span className="r6-meta">{ru ? "Проект · " : "Project · "}<bdi>{project}</bdi></span>
      {children}
    </section>}
  </ProfileLevel.Provider>;
}
