import { useEffect, useState } from "react";
import { readResources } from "../api/management";
import type { ManagedResourceItem } from "../api/types";
import { useI18n } from "../i18n";
import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";
import { EntryControlView } from "./EntryControlView";

type Props = { openProjects: () => void };
type Snapshot =
  | { phase: "loading" | "error" }
  | { phase: "ready"; groups: ManagedResourceItem[] };

export function ProjectEntryControl({ openProjects }: Props) {
  const session = useSession();
  const home = useHome();
  const en = useI18n().locale === "en";
  const project = home.activeProject;
  const context = home.homeContext;
  if (!session.operatorUI || !session.authenticated || !session.subjectId ||
      home.isOffline || home.lastError || home.viewState !== "READY" ||
      !context || context.subject_id !== session.subjectId ||
      !project?.project_id || !project.community_id || project.state !== "ACTIVE" ||
      project.project_id !== context.active_project_id ||
      project.community_id !== context.active_community_id ||
      project.community_id !== home.activeCommunityId ||
      project.community_id !== home.homeRead?.community_id) {
    return <section className="at-box">
      <p>{en ? "Open an active project to manage access." : "Откройте активный проект, чтобы управлять доступом."}</p>
      <button onClick={openProjects}>{en ? "My projects" : "Мои проекты"}</button>
    </section>;
  }
  return <ProjectResources
    key={JSON.stringify([session.subjectId, session.sessionId, project.project_id, project.community_id])}
    tenantId={project.project_id} communityId={project.community_id} projectName={project.name}
    openProjects={openProjects} />;
}

function ProjectResources({ tenantId, communityId, projectName, openProjects }: Props & {
  tenantId: string; communityId: string; projectName: string;
}) {
  const en = useI18n().locale === "en";
  const [snapshot, setSnapshot] = useState<Snapshot>({ phase: "loading" });
  const [revision, reload] = useState(0);
  const [selected, select] = useState("");
  useEffect(() => {
    let live = true;
    void readResources(tenantId).then(({ result }) => {
      if (!live) return;
      const groups = result.items.filter(item =>
        item.community_id === communityId && item.resource_type === "GROUP");
      if (new Set(groups.map(item => item.resource_id)).size !== groups.length ||
          groups.some(item => !item.resource_id.trim() || !item.name.trim() ||
            !Number.isSafeInteger(item.version) || item.version < 1)) {
        setSnapshot({ phase: "error" });
        return;
      }
      setSnapshot({ phase: "ready", groups });
    }).catch(() => { if (live) setSnapshot({ phase: "error" }); });
    return () => { live = false; };
  }, [tenantId, communityId, revision]);

  const groups = snapshot.phase === "ready" ? snapshot.groups : [];
  const verified = groups.filter(g => g.state === "VERIFIED" || g.state === "ACTIVE");
  const resource = verified.find(g => g.resource_id === selected) ?? verified[0];
  return <section className="stack-md" aria-labelledby="entry-title">
    <div className="stack-xs">
      <h1 id="entry-title">{en ? "Access control" : "Контроль доступа"}</h1>
      <p className="text-muted">{projectName}</p>
    </div>
    {snapshot.phase === "loading" ? <p role="status">{en ? "Loading groups…" : "Загружаем группы…"}</p>
      : snapshot.phase === "error" ? <div className="at-box">
          <p role="alert">{en ? "Couldn’t load the project’s groups." : "Не удалось загрузить группы проекта."}</p>
          <button onClick={() => { setSnapshot({ phase: "loading" }); reload(n => n + 1); }}>
            {en ? "Try again" : "Повторить"}
          </button>
        </div>
      : !resource ? <div className="at-box" data-testid={groups.length ? "entry-pending" : "entry-empty"}>
          <h2>{groups.length
            ? (en ? "Verify your group" : "Подтвердите группу")
            : (en ? "Connect a group" : "Подключите группу")}</h2>
          <p>{en ? "Choose Continue next to this project to connect and verify a Telegram group."
            : "В списке проектов нажмите «Продолжить» рядом с этим проектом, чтобы подключить и подтвердить группу Telegram."}</p>
          <button data-testid="entry-projects" onClick={openProjects}>
            {en ? "Go to projects" : "Перейти к проектам"}
          </button>
        </div>
      : <>
          {verified.length === 1 ? <h2>{resource.name}</h2> :
            <label className="stack-xs">{en ? "Group" : "Группа"}
              <select className="field-input" value={resource.resource_id} onChange={e => select(e.target.value)}>
                {verified.map(g => <option key={g.resource_id} value={g.resource_id}>{g.name}</option>)}
              </select>
            </label>}
          <EntryControlView key={resource.resource_id} managed={{ tenantId, communityId, resource }} />
        </>}
  </section>;
}
