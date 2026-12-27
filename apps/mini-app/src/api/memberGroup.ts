import { readCommunityHome } from "./onboarding";
import { fetchSpacesProjection } from "./spaces";

type TelegramWindow = Window & {
  Telegram?: { WebApp?: { openTelegramLink?: (url: string) => void } };
};

export function isMemberGroupLink(url: unknown): url is string {
  return typeof url === "string" && /^https:\/\/t\.me\/c\/[1-9][0-9]{0,11}\/[1-9][0-9]{0,9}$/.test(url);
}

// Never persist a destination or accept a topic URL, invite token or client chat ID.
export async function openMemberGroup(
  project: string, community: string, subject: string, resource: string, signal: AbortSignal,
) {
  const { result: home } = await readCommunityHome({ kind: "TENANT", tenant_id: project }, community);
  if (signal.aborted || home.community_id !== community || home.grant?.state !== "GRANTED" ||
      !home.permitted_actions.some(a => a.command_id === "space.list")) throw Error();

  const { result } = await fetchSpacesProjection(project, {
    communityId: community, kind: "PRIVATE_CHAT", resourceId: resource, signal,
  });
  const item = result.spaces[0];
  const url = "member_group_url" in result ? result.member_group_url : null;
  if (signal.aborted || result.tenant_id !== project || result.community_id !== community ||
      result.target_subject_id !== subject || result.has_blocking_sanction !== false ||
      !result.permitted_actions.includes("space.list") || result.spaces.length !== 1 ||
      item.tenant_id !== project || item.community_id !== community || item.resource_id !== resource ||
      item.kind !== "PRIVATE_CHAT" || item.navigation_only !== false || item.observation_state !== "PRESENT" ||
      item.effective_grant_state !== "GRANTED" || item.grant_state !== "GRANTED" || !item.effective_grant_id ||
      !result.grants.some(g => g.grant_id === item.effective_grant_id && g.state === "GRANTED" &&
        g.tenant_id === project && g.community_id === community && g.resource_id === resource &&
        g.subject_id === subject) || !isMemberGroupLink(url)) throw Error();

  const app = (window as TelegramWindow).Telegram?.WebApp;
  if (app?.openTelegramLink) app.openTelegramLink(url);
  else window.location.assign(url);
}
