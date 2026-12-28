import { R3Title } from "../components/R3";
import "../components/s4.css";
import { useEffect, useRef, useState } from "react";
import { personalProjects, type Workspace } from "../api/ftProjects";
import { readResources } from "../api/management";
import type { ManagedResourceItem } from "../api/types";
import { useI18n } from "../i18n";
import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";
import { EntryControlView } from "./EntryControlView";

type Props = {
  openProjects: () => void;
  openConnection?: (project: string, community: string) => void;
};
type Snapshot =
  | { phase: "loading" | "error" }
  | { phase: "ready"; groups: ManagedResourceItem[] };

export function ProjectEntryControl({ openProjects, openConnection }: Props) {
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
    openConnection={project.presentation_role === "OWNER" && project.project_id.startsWith("ft-project-")
      ? openConnection : undefined}
    openProjects={openProjects} />;
}

function ProjectResources({ tenantId, communityId, projectName, openProjects, openConnection }: Props & {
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

  const pending = useRef<AbortController | null>(null);
  const [opening, setOpening] = useState(false);
  const [failed, setFailed] = useState(false);
  useEffect(() => () => pending.current?.abort(), [!!openConnection]);

  async function resume() {
    if (!openConnection || pending.current) return;
    const controller = new AbortController();
    pending.current = controller;
    setOpening(true);
    setFailed(false);
    const matches = (w: Workspace) => w.selected_project_id === tenantId &&
      w.projects.some(p => p.project_id === tenantId && p.community_id === communityId &&
        p.state === "ACTIVE" && !p.links_stale && p.connection_assurance === "DEVICE_ED25519_V1");
    try {
      const before = await personalProjects({ op: "list" }, controller.signal);
      if (controller.signal.aborted) return;
      if (!matches(before)) throw Error();
      const after = await personalProjects({
        op: "activate", project_id: tenantId, expected_version: before.version,
      }, controller.signal);
      if (controller.signal.aborted) return;
      if (!matches(after) || after.version !== before.version) throw Error();
      openConnection(tenantId, communityId);
    } catch {
      if (!controller.signal.aborted) setFailed(true);
    } finally {
      pending.current = null;
      setOpening(false);
    }
  }

  const groups = snapshot.phase === "ready" ? snapshot.groups : [];
  const verified = groups.filter(g => g.state === "VERIFIED" || g.state === "ACTIVE");
  const resource = verified.find(g => g.resource_id === selected) ?? verified[0];
  return <section className="s4-panel stack-md s3-scope s5-entry" aria-labelledby="entry-title">
    <div className="r3-card stack-xs">
      <div id="entry-title"><R3Title title={en ? "Access control" : "Контроль доступа"} help={en ? "Policy changes apply to new attempts. Check previous attempts and deadlines separately." : "Изменения режима применяются к новым попыткам. У предыдущих попыток свои условия и сроки."} /></div>
      <p className="text-muted">{projectName}</p>
      <small>{en ? "Check the selected group and bot permissions before changing entry rules." :
        "Перед изменением правил проверьте выбранную группу и права бота."}</small>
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
          {openConnection ? <>
            <p>{en
              ? "Select “Continue setup” to connect and verify the Telegram group for this project."
              : "Нажмите «Продолжить подключение», чтобы подключить и подтвердить группу Telegram для этого проекта."}</p>
            <button type="button" disabled={opening} onClick={() => void resume()}>
              {opening ? (en ? "Checking project…" : "Проверяем проект…")
                : (en ? "Continue setup" : "Продолжить подключение")}
            </button>
            {failed && <p role="alert">{en
              ? "Could not confirm the selected project. Check it in My projects."
              : "Не удалось подтвердить выбранный проект. Проверьте его в списке проектов."}</p>}
          </> : <p>{en ? "The project owner can connect and verify the group."
            : "Подключить и подтвердить группу может владелец проекта."}</p>}
          <button data-testid="entry-projects" onClick={openProjects}>
            {en ? "Go to projects" : "Перейти к проектам"}
          </button>
        </div>
      : <>
          {verified.length === 1 && <strong>{resource.name}</strong>}
          {verified.length > 1 &&
            <label className="stack-xs">{en ? "Group" : "Группа"}
              <select className="field-input" value={resource.resource_id} onChange={e => select(e.target.value)}>
                {verified.map(g => <option key={g.resource_id} value={g.resource_id}>{g.name}</option>)}
              </select>
            </label>}
          <EntryControlView key={resource.resource_id} managed={{ tenantId, communityId, resource }} />
        </>}
  </section>;
}
