import "../components/S4R6.css";
import { isMemberGroupLink, openMemberGroup } from "../api/memberGroup";
import { useEffect, useRef, useState } from "react";
import { fetchSpacesProjection } from "../api/spaces";
import { readCommunityHome } from "../api/onboarding";
import { SafeDialog } from "../components/SafeDialog";
import { routeToPath } from "../router";

type Group = { id: string; name: string; observation: string; linked?: boolean };
type Props = { project: string; community: string; subject: string; en: boolean };

function TelegramEntry({ project, community, subject, en, resource }: Props & { resource: string }) {
  const pending = useRef<AbortController | null>(null);
  const [state, setState] = useState<"ready" | "checking" | "unavailable">("ready");
  useEffect(() => () => pending.current?.abort(), [project, community, subject, resource]);

  async function enter() {
    if (pending.current) return;
    const controller = new AbortController();
    pending.current = controller;
    setState("checking");
    try {
      await openMemberGroup(project, community, subject, resource, controller.signal);
      if (!controller.signal.aborted) setState("ready");
    } catch {
      if (!controller.signal.aborted) setState("unavailable");
    } finally {
      pending.current = null;
    }
  }

  return <>
    <button disabled={state === "checking"} onClick={() => void enter()}>
      {en ? "Open in Telegram" : "Открыть в Telegram"}
    </button>
    {state === "unavailable" && <p role="alert">{en
      ? "The group link is unavailable. Refresh and check your access."
      : "Переход в группу недоступен. Обновите страницу и проверьте доступ."}</p>}
  </>;
}

export function MemberGroupEntry({ project, community, subject, en }: Props) {
  const [groups, setGroups] = useState<Group[]>([]);
  const [selection, select] = useState<string>();
  const [opened, open] = useState<Group>();
  const [failed, fail] = useState(false);
  const [busy, wait] = useState(true);

  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    async function check() {
      if (selection) {
        const { result: home } = await readCommunityHome({ kind: "TENANT", tenant_id: project }, community);
        if (signal.aborted) return;
        if (home.community_id !== community || home.grant?.state !== "GRANTED" ||
            !home.permitted_actions.some(a => a.command_id === "space.list")) throw Error();
      }
      const { result } = await fetchSpacesProjection(project, {
        communityId: community, kind: "PRIVATE_CHAT", resourceId: selection, signal,
      });
      if (signal.aborted) return;
      if (result.tenant_id !== project || result.community_id !== community ||
          result.target_subject_id !== subject || result.has_blocking_sanction !== false ||
          !result.permitted_actions.includes("space.list")) throw Error();
      const available = result.spaces.filter(item =>
        item.tenant_id === project && item.community_id === community &&
        item.kind === "PRIVATE_CHAT" && item.navigation_only === false &&
        item.grant_state === "GRANTED" && item.effective_grant_state === "GRANTED" &&
        item.effective_grant_id && item.resource_id && item.name?.trim() &&
        result.grants.some(g => g.grant_id === item.effective_grant_id && g.state === "GRANTED" &&
          g.subject_id === subject && g.community_id === community && g.tenant_id === project &&
          g.resource_id === item.resource_id)
      ).map(item => ({ id: item.resource_id, name: item.name, observation: item.observation_state }));
      if (selection) {
        if (available.length !== 1 || available[0].id !== selection) throw Error();
        open({...available[0], linked: "member_group_url" in result && isMemberGroupLink(result.member_group_url)});
      } else {
        setGroups(available);
      }
      wait(false);
    }
    check().catch(() => {
      if (!signal.aborted) {
        setGroups([]);
        fail(true);
        wait(false);
      }
    });
    return () => controller.abort();
  }, [project, community, subject, selection]);

  if (failed) return <p role="alert">{en ? "Could not verify access. Refresh the community page."
    : "Не удалось подтвердить доступ. Обновите страницу сообщества."}</p>;
  if (busy) return <p role="status">{en ? "Checking group access…" : "Проверяем доступ к группам…"}</p>;
  if (!groups.length) return <p>{en ? "No groups available yet." : "Доступных групп пока нет."}</p>;

  return <section data-s4r6="">
    <h2>{en ? "Available groups" : "Доступные группы"}</h2>
    <div className="s4r6-list r6-list">{groups.map(group => <button className="r6-row s4r6-link" key={group.id} onClick={() => {
      wait(true);
      select(group.id);
    }}><strong>{group.name}</strong><small>{en ? "Open group" : "Открыть группу"}</small></button>)}</div>
    <SafeDialog open={!!opened} title={opened?.name ?? ""} onClose={() => {
      open(undefined);
      wait(true);
      select(undefined);
    }}>
      <p>{en ? "Group access granted." : "Доступ к группе выдан."}</p>
      <p>{opened?.observation === "PRESENT"
        ? (en ? "You were a member at the last check." : "При последней проверке вы состояли в группе.")
        : (en ? "Membership is unconfirmed." : "Участие в группе не подтверждено.")}</p>
      {opened?.observation === "PRESENT" && !opened.linked && <p>{en ? "Group link unavailable." : "Ссылка на группу недоступна."}</p>}
      {opened?.observation === "PRESENT" && opened.linked && <TelegramEntry
        project={project} community={community} subject={subject} en={en} resource={opened.id} />}
      <a className="btn btn-primary" href={routeToPath({ kind: "spaces" })}>
        {en ? "Go to spaces" : "Перейти в пространства"}
      </a>
    </SafeDialog>
  </section>;
}
