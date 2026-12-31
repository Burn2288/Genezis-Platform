import { R7Hint } from "../components/R7Support";
import { S3R6Step } from "../components/S3R6Step";
import { R3Title } from "../components/R3";
import { useEffect, useRef, useState } from "react";
import { callContract, newRequestId, newIdempotencyKey, isApiError } from "../api/client";
import { bindDevice, prepareDevice, confirmDevice, proveDevice } from "../api/ftConnection";
import { readResources, invitationAddress, cancelInvitation, cancelInvitationCommand, cancelInvitationRequest, acceptCapability, listTeam, memberWorkOptions, teamInviteOptions, teamInviteCommand, teamInviteRequest, submitTeamInvite } from "../api/management";
import type { TeamMemberItem, CapabilityRevokeResult, ManagedResourceItem, TeamInvitationItem, TeamListResult } from "../api/types";
import { useI18n, type Locale } from "../i18n";
import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";
import type { TeamViewProps } from "./TeamView";

const rights: Record<string, Record<Locale, string>> = {
  "project.read": { ru: "Смотреть проект", en: "View project" },
  "team.read": { ru: "Смотреть команду", en: "View team" },
  "capability.delegate": {
    ru: "Выдавать и отзывать права",
    en: "Grant and revoke permissions",
  },
  "binding.read": {
    ru: "Смотреть подключение бота",
    en: "View bot connection",
  },
  "binding.manage": {
    ru: "Управлять подключением бота",
    en: "Manage bot connection",
  },
  "binding.custody.status.read": {
    ru: "Проверять статус ключа бота",
    en: "Check bot key status",
  },
  "operation.read": { ru: "Смотреть операции", en: "View activity" },
  "operation.self": { ru: "Смотреть свои операции", en: "View your activity" },
  "form.publish": { ru: "Публиковать анкеты", en: "Publish forms" },
  "access.manage": { ru: "Управлять доступом", en: "Manage access" },
  "moderation.restrict": {
    ru: "Ограничивать участников",
    en: "Restrict members",
  },
  "ticket.read": { ru: "Читать обращения", en: "Read support tickets" },
  "ticket.self": {
    ru: "Работать со своими обращениями",
    en: "Manage your tickets",
  },
  "appeal.review": { ru: "Рассматривать жалобы", en: "Review appeals" },
  "data.export": { ru: "Выгружать данные", en: "Export data" },
  "diagnostics.read": {
    ru: "Проверять работу проекта",
    en: "Check project health",
  },
  "ticket.assign": { ru: "Назначать исполнителя", en: "Assign tickets" },
  "ticket.review": { ru: "Проверять обращения", en: "Review tickets" },
  "ticket.reply": { ru: "Отвечать на обращения", en: "Reply to tickets" },
  "ticket.escalate": { ru: "Передавать обращения", en: "Escalate tickets" },
  "ticket.resolve": { ru: "Решать обращения", en: "Resolve tickets" },
  "ticket.close": { ru: "Закрывать обращения", en: "Close tickets" },
  "ticket.reopen": { ru: "Открывать обращения повторно", en: "Reopen tickets" },
  "support.availability": {
    ru: "Смотреть график поддержки",
    en: "View support hours",
  },
  "submission.self_or_privacy_agent": {
    ru: "Работать с личными данными заявок",
    en: "Handle personal data in applications",
  },
};
const roles: Record<string, Record<Locale, string>> = {
  OWNER: { ru: "Владелец", en: "Owner" },
  ADMIN: { ru: "Администратор", en: "Admin" },
  MODERATOR: { ru: "Модератор", en: "Moderator" },
  MEMBER: { ru: "Участник", en: "Member" },
};
const states: Record<string, Record<Locale, string>> = {
  ACCEPTED: { ru: "Принято", en: "Accepted" },
  REVOKED: { ru: "Отозвано", en: "Revoked" },
  EXPIRED: { ru: "Срок истёк", en: "Expired" },
};
type Notice = "accepted" | "denied" | "loadFailed" | "unknown" | "acceptFailed";
const messages = {
  ru: {
    selectProject: "Выберите активный проект, чтобы увидеть команду.",
    projectMember: "Участник проекта",
    telegram: "Telegram № ",
    otherPermission: "Другое право проекта",
    denied: "Нет доступа к команде.",
    loadFailed: "Не удалось загрузить команду.",
    unknown: "Результат неизвестен. Обновите команду перед повтором.",
    acceptFailed: "Не удалось принять приглашение. Обновите команду.",
    accepted: "Приглашение принято.",
    you: "Вы",
    invitedBy: "Вас приглашает ",
    sender: "Отправитель · ",
    until: "До ",
    groupOnly: "Только для группы",
    wholeProject: "Весь проект",
    accept: "Принять приглашение",
    title: "Команда",
    refresh: "Обновить",
    accepting: "Принимаем приглашение…",
    loading: "Загружаем команду…",
    code: "Код приглашения",
    codeHint: "Код приглашает в команду проекта. Он не даёт доступа к группе. Войдите с приглашённого аккаунта и вставьте код от владельца проекта.",
    acceptCode: "Принять по коду",
    incoming: "Входящие приглашения",
    members: "Участники",
    empty: "В команде пока никого нет.",
    permissions: "Права",
    none: "Нет активных прав",
    pending: "Ожидают ответа",
    history: "История приглашений",
  },
  en: {
    selectProject: "Select an active project to view its team.",
    projectMember: "Project member",
    telegram: "Telegram #",
    otherPermission: "Other project permission",
    denied: "You don’t have access to this team.",
    loadFailed: "Couldn’t load the team.",
    unknown:
      "We couldn’t confirm the result. Refresh the team before trying again.",
    acceptFailed: "Couldn’t accept the invitation. Refresh the team.",
    accepted: "Invitation accepted.",
    you: "You",
    invitedBy: "Invited by ",
    sender: "From · ",
    until: "Expires ",
    groupOnly: "Group only",
    wholeProject: "Entire project",
    accept: "Accept invitation",
    title: "Team",
    refresh: "Refresh",
    accepting: "Accepting invitation…",
    loading: "Loading team…",
    code: "Invitation code",
    codeHint: "This code invites you to the project team. It does not grant access to the group. Sign in with the invited account and paste the project owner’s code.",
    acceptCode: "Accept with code",
    incoming: "Invitations for you",
    members: "Members",
    empty: "No team members yet.",
    permissions: "Permissions",
    none: "No active permissions",
    pending: "Awaiting a response",
    history: "Invitation history",
  },
} as const;

const row = {
  display: "flex",
  alignItems: "center",
  justifyContent: "space-between",
  gap: 10,
  flexWrap: "wrap",
} as const;
const summary = { cursor: "pointer", paddingBlock: 13, minHeight: 48 };
const stack = {
  display: "grid",
  gap: 12,
  minWidth: 0,
  gridTemplateColumns: "minmax(0, 1fr)",
};
function InvitationCode({ code }: { code: string }) {
  const { locale } = useI18n();
  const ru = locale === "ru";
  const [status, setStatus] = useState<"copied" | "manual">();
  async function copyCode() {
    try {
      await navigator.clipboard.writeText(code);
      setStatus("copied");
    } catch {
      setStatus("manual");
    }
  }
  return <div style={stack}>
    <button type="button" onClick={copyCode}>
      {ru ? "Скопировать код" : "Copy invitation code"}
    </button>
    {status && <div role="status">
      {status === "copied" && (ru ? "Код скопирован" : "Code copied")}
      {status === "manual" && (ru ? "Нажмите на код и выберите «Копировать»." : "Tap the code and choose Copy.")}
    </div>}
    {status === "manual" && <input aria-label={ru ? "Исходящий код для копирования" : "Outgoing code to copy"}
      readOnly value={code} onFocus={e => e.currentTarget.select()} onClick={e => e.currentTarget.select()}
      style={{ minWidth: 0, width: "100%" }} />}
    <details>
      <summary style={summary}>{ru ? "Показать код" : "Show code"}</summary>
      <code style={{ userSelect: "all", overflowWrap: "anywhere" }}>{code}</code>
    </details>
    <small>{ru ? "Передайте код только адресату. Ввод кода — на главной."
      : "Share only with the invitee. They enter the code on Home."}</small>
  </div>;
}

function InvitationCodeField({ disabled = false, project = false }: { disabled?: boolean; project?: boolean }) {
  const { locale } = useI18n();
  const [pasted, setPasted] = useState(false);
  return <>
    <label>{project ? (locale === "ru" ? "Входящий код команды этого проекта" : "Incoming code for this project team") :
      (locale === "ru" ? "Код для вступления в команду проекта" : "Project team invitation code")}
      <input data-testid={project ? "team-incoming-code" : "join-project-code"} type="password" name="code" required maxLength={257} disabled={disabled}
        autoComplete="off" autoCapitalize="none" autoCorrect="off" spellCheck={false}
        style={{ width: "100%", minWidth: 0 }}
        onInput={e => setPasted((e.nativeEvent as InputEvent).inputType === "insertFromPaste" &&
          !!e.currentTarget.value.trim())} />
    </label>
    <small role="status">{pasted && (locale === "ru" ? "Код вставлен." : "Code pasted.")}</small>
  </>;
}

// Mounted on personal home, including sessions with no visible projects.
export function TeamInvitationEntry({ onAuthorityRefresh }: { onAuthorityRefresh: () => Promise<void> }) {
  const session = useSession();
  const { locale } = useI18n();
  const copy = messages[locale];
  const ru = locale === "ru";
  const [notice, report] = useState<"accepted" | "unknown" | "failed">();
  const [busy, wait] = useState(false);
  const writing = useRef(false);
  if (!session.authenticated || !session.subjectId || !session.operatorUI) return null;

  async function join(code: string) {
    if (writing.current || notice === "accepted" || notice === "unknown") return;
    writing.current = true;
    wait(true);
    report(undefined);
    let sent = false;
    try {
      const address = invitationAddress(code);
      sent = true;
      const { result } = await acceptCapability(address);
      if (result.state !== "ACTIVE" || result.invitation_version !== address.expected_version + 1)
        throw Error();
      report("accepted");
    } catch (err) {
      report(sent && (!isApiError(err) || err.unknown || err.offline) ? "unknown" : "failed");
    } finally {
      writing.current = false;
      wait(false);
    }
  }

  return (
    <details className="at-profile-details r82-invitation r82-team-invitation">
      <summary>{ru ? "Войти в команду проекта" : "Join a project team"}</summary>
      <div className="r82-invitation-help">
        <R7Hint ru={ru} title={ru ? "Команда проекта" : "Project team"}
          detail={copy.codeHint + (ru
            ? " Права зависят от роли в подтверждённом приглашении."
            : " Permissions depend on the role in the confirmed invitation.")}/>
      </div>
      <div className="at-box r82-team-invitation-body" style={stack}>
      {notice === "accepted" || notice === "unknown" ? (
        <>
          <p role="status">{notice === "accepted" ? copy.accepted :
            ru ? "Результат неизвестен. Проверьте список проектов." : "Result unknown. Check your projects."}</p>
          <button type="button" disabled={busy} onClick={async () => {
            wait(true);
            try {
              await onAuthorityRefresh();
              report(undefined);
            } catch { /* Keep the outcome visible and allow refresh again. */ }
            finally { wait(false); }
          }}>{ru ? "Обновить проекты" : "Refresh projects"}</button>
        </>
      ) : (
        <form autoComplete="off" className="r7-invite" onSubmit={e => {
          e.preventDefault();
          void join(String(new FormData(e.currentTarget).get("code") ?? ""));
        }}>
          <div className="r7-s4-bar r82-invitation-note">
            <small>{ru ? "Доступ к команде, без вступления в группу"
              : "Team access without joining the group"}</small>
          </div>
          <InvitationCodeField disabled={busy} />
          <button disabled={busy}>{busy ? copy.accepting : copy.acceptCode}</button>
          {notice === "failed" && <p role="alert">{ru
            ? "Проверьте код и убедитесь, что приглашение адресовано вам."
            : "Check the code and make sure the invitation is for you."}</p>}
        </form>
      )}
      </div>
    </details>
  );
}

type RosterOptions = { moderationStart?: "members" | "invites" | "history" | "invite" };
export function TeamPersonal(props: TeamViewProps & RosterOptions) {
  const { locale } = useI18n();
  const copy = messages[locale];
  const home = useHome();
  const session = useSession();
  const project = home.activeProject;
  if (
    !session.authenticated ||
    !session.subjectId ||
    session.subjectId !== props.currentSubjectId ||
    home.homeContext?.subject_id !== session.subjectId ||
    home.viewState !== "READY" ||
    home.lastError ||
    home.isOffline ||
    project?.state !== "ACTIVE" ||
    project.project_id !== props.tenantId ||
    home.homeContext.active_project_id !== props.tenantId ||
    !project.community_id ||
    project.community_id !== props.communityId ||
    project.community_id !== home.homeRead?.community_id
  ) {
    return <p role="status">{copy.selectProject}</p>;
  }
  return <Roster {...props} subject={session.subjectId} name={project.name} />;
}


const activityLabels = {
  INVITED: { ru: "Приглашение создано", en: "Invitation created" },
  REINVITED: { ru: "Повторное приглашение создано", en: "New invitation created" },
  ACCEPTED: { ru: "Приглашение принято", en: "Invitation accepted" },
  CANCELLED: { ru: "Приглашение отменено", en: "Invitation cancelled" },
  EXPIRED: { ru: "Срок приглашения истёк", en: "Invitation expired" },
  ACCESS_REVOKED: { ru: "Доступ отозван", en: "Access revoked" },
};

type TeamActivity = {
  action: keyof typeof activityLabels;
  previous_role_label?: string;
  at: string | null;
  recipient_subject_id: string;
  role_label: string;
  resource_id?: string | null;
};

function Roster({
  tenantId,
  communityId,
  subject,
  name,
  moderationStart,
  onAuthorityRefresh,
}: TeamViewProps & RosterOptions & { subject: string; name: string }) {
  const { locale } = useI18n();
  const copy = messages[locale];
  const role = (key: string) => roles[key]?.[locale] ?? roles.MEMBER[locale];
  const label = (cap: string) => rights[cap]?.[locale] ?? copy.otherPermission;
  const [query, setQuery] = useState("");
  const [team, setTeam] = useState<TeamListResult & { team_activity?: TeamActivity[] }>();
  const [resources, setResources] = useState<ManagedResourceItem[]>([]);
  const [resourceStatus, setResourceStatus] = useState<"loading" | "ready" | "error">("loading");
  const [view, navigate] = useState<"members" | "invites" | "history" | "invite">(moderationStart ?? "members");
  const [replacement, replace] = useState<Replacement>();
  const [revoked, setRevoked] = useState<"work" | "revoked">();
  const [cancelled, setCancelled] = useState(false);
  const resourceName = (id: string) => resources.find(r => r.resource_id === id)?.name ??
    (locale === "ru" ? "Ограниченный доступ к ресурсу" : "Resource-only access");
  const [sentInvite, setSentInvite] = useState(false);
  const [byCode, setByCode] = useState(false);
  const [busy, setBusy] = useState(true);
  const [notice, setNotice] = useState<Notice[]>([]);
  const [now, setNow] = useState(Date.now);
  const seq = useRef(0);
  const writing = useRef(false);
  async function refresh(receipt?: "accepted" | "created" | "cancelled" | "revoked" | "work") {
    const request = ++seq.current;
    setBusy(true);
    setSentInvite(receipt === "created");
    setCancelled(receipt === "cancelled");
    setRevoked(receipt === "revoked" || receipt === "work" ? receipt : undefined);
    replace(undefined);
    setResources([]);
    setResourceStatus("loading");
    const messagesAfterAccept: Notice[] = receipt === "accepted" ? ["accepted"] : [];
    setNotice(messagesAfterAccept);
    setByCode(false);
    try {
      const { result } = await listTeam(tenantId);
      if (request !== seq.current) return;
      if (result.project_id !== tenantId) throw new Error();
      setTeam(result);
      if (teamInviteOptions(result, subject).length) {
        void readResources(tenantId).then(({ result: list }) => {
          if (request !== seq.current) return;
          setResources(list.items.filter(r => r.community_id === communityId &&
            r.state === "ACTIVE" && r.version > 0 && r.resource_id?.trim() && r.name?.trim()));
          setResourceStatus("ready");
        }).catch(() => { if (request === seq.current) setResourceStatus("error"); });
      }
      setNow(Date.now());
      return result;
    } catch (err) {
      if (request !== seq.current) return;
      setTeam(undefined);
      const denied = isApiError(err) && err.httpStatus === 403;
      setByCode(!receipt && denied);
      setNotice([...messagesAfterAccept, denied ? "denied" : "loadFailed"]);
    } finally {
      if (request === seq.current) setBusy(false);
    }
  }
  useEffect(() => {
    void refresh();
    return () => {
      seq.current++;
    };
  }, [tenantId]);
  useEffect(() => {
    const expiry = Math.min(
      ...(team?.invitations ?? [])
        .filter((i) => i.state === "PENDING")
        .map((i) => Date.parse(i.expires_at))
        .filter((t) => t > now),
    );
    if (!Number.isFinite(expiry)) return;
    const timer = window.setTimeout(
      () => setNow(Date.now()),
      Math.min(2_147_483_647, Math.max(1, expiry - Date.now())),
    );
    return () => window.clearTimeout(timer);
  }, [team, now]);

  async function accept(i: TeamInvitationItem | string) {
    if (busy || writing.current) return;
    if (typeof i === "string") {
      if (!byCode || !i.trim()) return;
    } else if (
      i.recipient_subject_id !== subject ||
      i.state !== "PENDING" ||
      !(Date.parse(i.expires_at) > Date.now())
    )
      return;
    setByCode(false);
    writing.current = true;
    const request = seq.current;
    setBusy(true);
    setNotice([]);
    try {
      const { result } = await acceptCapability(
        typeof i === "string" ? invitationAddress(i, tenantId) :
          { tenant_id: tenantId, invitation_id: i.id, expected_version: i.version },
      );
      if (result.state !== "ACTIVE") throw new Error();
    } catch (err) {
      if (request === seq.current) {
        setTeam(undefined);
        setNotice([
          !isApiError(err) || err.unknown || err.offline
            ? "unknown"
            : "acceptFailed",
        ]);
        setBusy(false);
      }
      return;
    } finally {
      writing.current = false;
    }
    if (request !== seq.current) return;
    await refresh("accepted");
    if (seq.current === request + 1) {
      try {
        await onAuthorityRefresh?.();
      } catch {
        // The host reports authority refresh failures.
      }
    }
  }

  const person = (id: string) => {
    if (id === subject) return copy.you;
    return /^subj-tg-\d+$/.test(id)
      ? copy.telegram + id.slice(8)
      : copy.projectMember;
  };
  const term = query.trim().toLocaleLowerCase(locale);
  const matches = (member: TeamMemberItem) => [person(member.subject_id), role(member.role_label)]
    .some(value => value.toLocaleLowerCase(locale).includes(term));
  const searchLabel = locale === "ru" ? "Поиск по участнику или роли" : "Find a member or role";
  const active = (i: TeamInvitationItem) =>
    i.state === "PENDING" && Date.parse(i.expires_at) > now;
  const pending = team?.invitations.filter(active) ?? [];
  const history = team?.invitations.filter((i) => !active(i)) ?? [];
  const mine = pending.filter((i) => i.recipient_subject_id === subject);
  const sent = pending.filter((i) => i.recipient_subject_id !== subject);
  function invitation(i: TeamInvitationItem) {
    const recipient = i.recipient_subject_id === subject;
    return (
      <article key={i.id} style={{ ...stack, paddingBlock: 8 }}>
        <strong>
          {recipient
            ? (active(i) ? copy.invitedBy : copy.sender) +
              person(i.inviter_subject_id)
            : person(i.recipient_subject_id)}
        </strong>
        <p>
          {role(i.role_label)} ·{" "}
          {active(i)
            ? copy.until +
              new Date(i.expires_at).toLocaleString(
                locale === "ru" ? "ru-RU" : "en-US",
                {
                  dateStyle: "short",
                  timeStyle: "short",
                },
              )
            : (states[i.state]?.[locale] ?? (i.state === "PENDING" && Date.parse(i.expires_at) <= now
              ? states.EXPIRED[locale] : ru ? "Статус неизвестен" : "Status unknown"))}
        </p>
        {active(i) && (
          <>
            <p>{i.resource_id ? resourceName(i.resource_id) : copy.wholeProject}</p>
            <p>{i.capabilities.map(label).join(" · ")}</p>
            {!recipient && i.inviter_subject_id === subject && (
              <InvitationCode key={i.id} code={tenantId + "/" + i.id} />
            )}
            {!recipient && i.inviter_subject_id === subject && team && !busy && teamInviteOptions(team, subject).length > 0 && (
              <CancelInvitation tenant={tenantId} subject={subject} invitation={i}
                done={async () => { await refresh("cancelled"); }} />
            )}
            {recipient && (
              <button disabled={busy} onClick={() => void accept(i)}>
                {copy.accept}
              </button>
            )}
          </>
        )}
      </article>
    );
  }
  const ru = locale === "ru";
  const canInvite = team && teamInviteOptions(team, subject).length > 0;
  if (team && canInvite && (view === "invite" || replacement)) return (
    <section className="r4-section s3-scope" data-r4-level="invite">
      <h1>{ru ? "Приглашение в проект" : "Project invitation"}</h1>
      <strong>{name}</strong>
      <TeamInvite moderator={!!moderationStart} cancelWork={() => { replace(undefined); navigate("members"); }}
        key={replacement?.recipient ?? "new"} replacement={replacement} team={team} resources={resources}
        resourceStatus={resourceStatus} subject={subject} lock={value => { writing.current = value; }}
        sent={async () => { navigate("invites"); await refresh("created"); }} />
    </section>
  );
  return (
    <div className="s3-scope r6-stack s3-team">
      <div style={row}>
        <R3Title title={copy.title} help={ru ? "Здесь вы управляете составом команды и правами в проекте. Приглашения не дают доступ к управлению платформой." :
          "Manage project members and permissions here. Invitations do not grant platform administration access."} />
        <div className="at-tabs">
          <button className="r4-secondary" disabled={busy} onClick={() => { if (!writing.current) void refresh(); }}>
            {copy.refresh}
          </button>
        </div>
      </div>
      <p>{name} · {ru ? "Права только в этом проекте" : "Access to this project only"}</p>
      {team && <>
        {canInvite && view === "members" && <button className="r4-primary" disabled={busy}
          onClick={() => navigate("invite")}>{ru ? "Пригласить" : "Invite"}</button>}
        <div className="r4-tabs">
          {(["members","invites","history"] as const).map((id,i) => <button key={id} type="button"
            aria-pressed={view === id} disabled={busy} onClick={() => navigate(id)}>
            {(ru ? ["Состав","Приглашения","История"] : ["Roster","Invites","History"])[i]}
            {id === "invites" && pending.length > 0 && ` · ${pending.length}`}
            {id === "invites" && pending.length > 0 ? " · " + pending.length : ""}
          </button>)}
        </div>
      </>}
      {revoked === "work" && <p role="status">{locale === "ru"
        ? "Рабочие права отозваны. Членство и свои обращения сохранены. Для других прав откройте карточку участника и создайте новое приглашение."
        : "Work permissions revoked. Membership and personal tickets remain. Open the member card to invite them again with different permissions."}</p>}
      {revoked === "revoked" && <p role="status">{locale === "ru" ? "Доступ отозван." : "Access revoked."}</p>}
      {cancelled && <p role="status">{locale === "ru" ? "Приглашение отменено." : "Invitation cancelled."}</p>}
      {sentInvite && <p role="status">{locale === "ru"
        ? "Приглашение создано. Передайте код из раздела «Ожидают ответа» получателю."
        : "Invitation created. Share the code from “Awaiting a response” with the recipient."}</p>}
      {notice.length > 0 && (
        <p role="status">{notice.map((key) => copy[key]).join(" ")}</p>
      )}
      {busy && !team && (
        <p role="status">{writing.current ? copy.accepting : copy.loading}</p>
      )}
      {byCode && (!team || view === "invites") && (
        <form autoComplete="off"
          className="at-box"
          style={stack}
          onSubmit={(e) => {
            e.preventDefault();
            // Pending CR-12 invitations start at version one. The server checks the recipient.
            void accept(
              String(new FormData(e.currentTarget).get("code") ?? ""),
            );
          }}
        >
          <p>{copy.codeHint}</p>
          <InvitationCodeField project />
          <button>{copy.acceptCode}</button>
        </form>
      )}
      {team && (
        <>
          {view === "invites" && !pending.length && <p>{ru ? "Нет активных приглашений" : "No active invitations"}</p>}
          {view === "invites" && mine.length > 0 && (
            <section className="at-box" style={stack}>
              <h2>{copy.incoming}</h2>
              <div className="s3-register">{mine.map(invitation)}</div>
            </section>
          )}
          {view === "invites" && sent.length > 0 && (
            <section className="at-box" style={stack}>
              <h2>{copy.pending}</h2>
              <div className="s3-register">{sent.map(invitation)}</div>
            </section>
          )}
          {view === "members" && <section className="r4-card s3-roster" style={stack}>
            <h2 style={{ margin: 0 }}>
              {copy.members} · {team.members.length}
            </h2>
            {team.members.length > 1 && <>
              <input type="search" aria-label={searchLabel} placeholder={searchLabel}
                value={query} onChange={e => setQuery(e.target.value)}
                style={{width:"100%", minWidth:0, boxSizing:"border-box", minHeight:44}} />
              {!team.members.some(matches) && <p role="status">{locale === "ru" ? "Совпадений нет" : "No matches"}</p>}
            </>}
            {!team.members.length && <p>{copy.empty}</p>}
            <div className="s3-register">{team.members.map((m) => (
              <details key={m.subject_id} hidden={team.members.length > 1 && !matches(m)}>
                <summary
                  style={{
                    ...summary,
                    display: "flex",
                    gap: 12,
                    alignItems: "center",
                  }}
                >
                  <span
                    aria-hidden="true"
                    style={{
                      background: "var(--accent-soft)",
                      color: "var(--accent-primary)",
                      borderRadius: "50%",
                      width: 40,
                      height: 40,
                      flexShrink: 0,
                      display: "grid",
                      placeItems: "center",
                      fontWeight: 700,
                    }}
                  >
                    {role(m.role_label)[0]}
                  </span>
                  <span style={{ flex: 1 }}>
                    <strong>{person(m.subject_id)}</strong>
                    <br />
                    <span style={{ color: "var(--ink-secondary)" }}>
                      {role(m.role_label)} · {m.state === "ACTIVE"
                        ? (ru ? "Активен" : "Active")
                        : (ru ? "Активность не подтверждена" : "Activity unconfirmed")}
                    </span>
                  </span>
                  <span style={{ color: "var(--accent-primary)" }}>
                    {copy.permissions} · {m.capabilities.length}
                  </span>
                </summary>
                {m.grants.map(g => g.resource_id && (
                  <p key={g.grant_id}>{resourceName(g.resource_id)}</p>
                ))}
                {m.capabilities.length ? (
                  <ul style={{ margin: 0, paddingLeft: 20, lineHeight: 1.7 }}>
                    {m.capabilities.map((k) => (
                      <li key={k}>{label(k)}</li>
                    ))}
                  </ul>
                ) : (
                  !m.grants.some(g => g.resource_id) && <p>{copy.none}</p>
                )}
                {!busy && !replacement && memberWorkOptions(team, subject, m.subject_id).length > 0 &&
                  <button type="button" onClick={() => {
                    if (!writing.current) replace({ recipient: m.subject_id, role: "MEMBER", scope: "*", capabilities: [], work: true });
                  }}>{locale === "ru" ? "Пригласить к работе" : "Invite to work"}</button>}
                {!busy && !replacement && <MemberAccess key={JSON.stringify([tenantId, m.grants])}
                  team={team} subject={subject} member={m} resources={resources}
                  done={async (next, work) => {
                    const updated = await refresh(work ? "work" : "revoked");
                    if (updated && !updated.members.some(item => item.subject_id === m.subject_id && item.state === "ACTIVE")) {
                      replace(next);
                    }
                  }} />}
              </details>
            ))}</div>
          </section>}
          {view === "history" && !history.length && !team.team_activity?.length && <p>{ru ? "История пуста" : "No activity yet"}</p>}
          {view === "history" && history.length > 0 && (
            <details className="at-box">
              <summary style={summary}>
                {copy.history} · {history.length}
              </summary>
              <div className="s3-register">{history.map(invitation)}</div>
            </details>
          )}
          {view === "history" && !busy && Array.isArray(team.team_activity) && (
            <details className="at-box">
              <summary style={summary}>
                {locale === "ru" ? "История действий" : "Team activity"} · {team.team_activity.length}
              </summary>
              {team.team_activity.length === 0 && (
                <p>{locale === "ru" ? "Действий пока нет" : "No activity yet"}</p>
              )}
              <div className="s3-register">{team.team_activity.map((event, index) => (
                <article key={index} style={{ ...stack, paddingBlock: 8 }}>
                  <strong>{activityLabels[event.action]?.[locale]}</strong>
                  <span>{person(event.recipient_subject_id)} · {event.action === "ACCEPTED" && event.previous_role_label
                    ? <>{locale === "ru" ? "Смена роли" : "Role change"} · {role(event.previous_role_label)} → {role(event.role_label)}</>
                    : role(event.role_label)}</span>
                  {event.resource_id && <span>{resourceName(event.resource_id)}</span>}
                  {event.at && Number.isFinite(Date.parse(event.at)) ? (
                    <time dateTime={event.at}>
                      {new Date(event.at).toLocaleString(locale === "ru" ? "ru-RU" : "en-US")}
                    </time>
                  ) : (
                    <span>{locale === "ru" ? "Дата не записана" : "Date not recorded"}</span>
                  )}
                </article>
              ))}</div>
            </details>
          )}
        </>
      )}
    </div>
  );
}

const staffPermissions = new Set([
  "ticket.assign", "ticket.review", "ticket.reply", "ticket.escalate",
  "ticket.resolve", "ticket.close", "ticket.reopen",
]);

function inviteTask(capability: string, ru: boolean) {
  switch (capability.split(".")[0]) {
    case "project":
    case "team": return ru ? "Проект и команда" : "Project and team";
    case "binding": return ru ? "Подключение бота" : "Bot connection";
    case "form":
    case "submission":
    case "access": return ru ? "Анкеты и доступ" : "Forms and access";
    case "moderation":
    case "appeal": return ru ? "Модерация и жалобы" : "Moderation and appeals";
    case "ticket":
    case "support": return ru ? "Поддержка" : "Support";
    case "data":
    case "operation":
    case "diagnostics": return ru ? "Данные и диагностика" : "Data and diagnostics";
    default: return ru ? "Другие права" : "Other permissions";
  }
}

function TeamInvite({ moderator, team, resources, resourceStatus, subject, lock, sent, replacement, cancelWork }: {
  moderator: boolean;
  cancelWork: () => void;
  replacement?: Replacement;
  resources: ManagedResourceItem[];
  resourceStatus: "loading" | "ready" | "error";
  team: TeamListResult;
  subject: string;
  lock: (value: boolean) => void;
  sent: () => Promise<void>;
}) {
  const { locale } = useI18n();
  const ru = locale === "ru";
  const [number, change] = useState(replacement?.recipient.slice(8) ?? "");
  const [role, choose] = useState(replacement?.role ?? (moderator ? "MODERATOR" : "MEMBER"));
  const [resource, pick] = useState(replacement?.scope ?? "");
  const [selected, select] = useState<string[]>(replacement?.capabilities ?? []);
  const [message, report] = useState("");
  const [waiting, wait] = useState(false);
  const [unknown, block] = useState(false);
  const [pending, review] = useState<{
    request: ReturnType<typeof teamInviteRequest>;
    challenge: Awaited<ReturnType<typeof confirmDevice>>;
  }>();
  const live = useRef(false);
  const running = useRef(false);
  useEffect(() => {
    live.current = true;
    return () => { live.current = false; };
  }, []);
  const work = replacement?.work === true;
  const form = useRef<HTMLFormElement>(null);
  useEffect(() => {
    if (work) form.current?.scrollIntoView?.({ block: "start" });
  }, [work]);
  const recipient = "subj-tg-" + number;
  const existing = team.members.some(m => m.subject_id === recipient && m.state === "ACTIVE");
  function choices(nextRole: string, nextScope: string, checked: string[]) {
    if (work) return existing && recipient === replacement?.recipient && nextRole === "MEMBER" && nextScope === "*"
      ? memberWorkOptions(team, subject, recipient).filter(c => c === "project.read" || c === "team.read") : [];
    const options = teamInviteOptions(team, subject, nextRole, nextScope);
    const staff = nextRole === "MODERATOR" && nextScope === "*" &&
      options.includes("ticket.read") && checked.includes("ticket.read");
    return options.filter(c => c !== "capability.delegate" && (staff || !staffPermissions.has(c)));
  }
  function updateSelection(nextRole: string, nextScope: string, checked: string[]) {
    const available = choices(nextRole, nextScope, checked);
    select(checked.filter(c => available.includes(c)));
  }
  const available = choices(role, resource, selected);
  const validSelection = selected.length > 0 && selected.every(c => available.includes(c));
  const groups = new Map<string, string[]>();
  for (const cap of available) {
    const task = inviteTask(cap, ru);
    const group = groups.get(task);
    if (group) group.push(cap);
    else groups.set(task, [cap]);
  }
  const permissionName = (cap: string) => rights[cap]?.[locale] ?? cap;
  async function submit() {
    if (running.current || unknown || (existing && !work) || !validSelection) return;
    running.current = true;
    lock(true);
    wait(true);
    report("");
    let sending = false;
    try {
      if (!pending) {
        if (!resource || (resource !== "*" && !resources.some(r => r.resource_id === resource))) throw Error();
        const request = teamInviteRequest(team, subject, recipient, role, selected, resource === "*" ? undefined : resource);
        const device = await prepareDevice(subject, team.project_id);
        if (!live.current) return;
        const challenge = await confirmDevice(device, teamInviteCommand, request);
        if (live.current) review({ request, challenge });
        return;
      }
      const { request, challenge } = pending;
      review(undefined);
      const expired = () => {
        if (Date.now() < challenge.expires) return false;
        report(ru ? "Время подтверждения истекло. Проверьте приглашение ещё раз. Выбранные права сохранены."
          : "Confirmation expired. Check the invitation again. Your selections are preserved.");
        return true;
      };
      if (expired()) return;
      if (challenge.enrolling) {
        await bindDevice(challenge.device);
        if (!live.current) return;
      }
      const proof = await proveDevice(challenge.device, teamInviteCommand, request,
        challenge.challenge, challenge.expires, () => live.current);
      if (!live.current) return;
      if (expired()) return;
      sending = true;
      await submitTeamInvite(request, proof);
      if (live.current) await sent();
    } catch (err) {
      if (!live.current) return;
      if (sending && (!isApiError(err) || err.unknown || err.offline)) {
        block(true);
        report(ru ? "Результат неизвестен. Обновите команду перед повтором."
          : "Outcome unknown. Refresh the team before retrying.");
      } else {
        report(ru ? "Не удалось подтвердить действие. Приглашение не отправлено."
          : "Could not confirm this action. Invitation not sent.");
      }
    } finally {
      running.current = false;
      lock(false);
      if (live.current) wait(false);
    }
  }
  const first = replacement ? (work ? 1 : 2) : 0;
  const [step, go] = useState(first);
  const ready = step === 0 ? /^[1-9][0-9]{0,15}$/.test(number) && !existing && recipient !== subject &&
    Number(number) <= 4503599627370495 : !!resource && validSelection &&
    (resource === "*" || resources.some(r => r.resource_id === resource));
  return (
      <form className="r4-form" ref={form} style={stack} onSubmit={e => {
        e.preventDefault();
        if (!ready || waiting || unknown) return;
        if (step < 2) go(step + 1);
        else void submit();
      }}>
        <button data-r4-back type="button" className="r4-back" disabled={waiting} onClick={() => {
          if (unknown || step === first) cancelWork();
          else { review(undefined); report(""); go(step-1); }
        }}>← {step === first || unknown ? messages[locale].title : (ru ? "Назад" : "Back")}</button>
        <S3R6Step current={step-first+1} total={3-first} />
        <h2>{(ru ? ["Получатель и роль","Ресурсы и права","Проверьте приглашение"] :
          ["Recipient and role","Resources and permissions","Review invitation"])[step]}</h2>
        <p className="r4-hint">{ru ? "Доступ действует только в проекте. Права платформы не меняются." :
          "This only grants project access. Platform permissions stay unchanged."}</p>
        {step === 2 && <section className="r4-card">
          <strong>Telegram № {number} · {roles[role][locale]}</strong>
          <p>{resource === "*" ? messages[locale].wholeProject : resources.find(r => r.resource_id === resource)?.name}</p>
          <p>{ru ? "Срок назначает сервер. Дата появится в приглашении после создания." :
            "The server sets the expiry. The invitation will show it after creation."}</p>
        </section>}
        {work && <>
          <strong>{ru ? "Получатель" : "Recipient"} · {number} · {roles.MEMBER[locale]} · {messages[locale].wholeProject}</strong>
          <p>{ru ? "Выберите одно или оба права. Роль и доступ к своим обращениям сохранятся."
            : "Choose one or both permissions. The member keeps their role and access to their own tickets."}</p>
        </>}
        <p>{ru ? "Роль не даёт прав. Выбранные права начнут действовать после принятия приглашения."
          : "Roles grant no permissions. Selected permissions apply after acceptance."}</p>
        {step !== 2 && <fieldset className="r4-form" disabled={(!!replacement && !work) || waiting || unknown || !!pending} style={stack}>
          {step === 0 && <>
          <label>{ru ? "Номер пользователя Telegram (ID)" : "Telegram user ID"}
            <input required inputMode="numeric" pattern="[1-9][0-9]{0,15}" maxLength={16}
              autoComplete="off" value={number} onChange={e => change(e.target.value)} />
          </label>
          <small>{ru ? "Введите цифровой ID аккаунта Telegram. Номер телефона не подходит."
            : "Enter the numeric Telegram account ID. Phone numbers cannot be used."}</small>
          {existing && <p>{memberWorkOptions(team, subject, recipient).length
            ? (ru ? "Откройте карточку участника и выберите «Пригласить к работе»."
              : "Open the member card and choose “Invite to work”.")
            : (ru ? "Уже в команде" : "Already on the team")}</p>}
          <label>{ru ? "Роль" : "Role"}
            <select value={role} onChange={e => {
              choose(e.target.value);
              updateSelection(e.target.value, resource, selected);
            }}>
              {["MEMBER", "MODERATOR"].map(r => <option key={r} value={r}>{roles[r][locale]}</option>)}
            </select>
          </label>
          </>}
          {step === 1 && !work && <>
          <label>{ru ? "Область доступа" : "Access scope"}
            <select value={resource} required onChange={e => {
              pick(e.target.value);
              updateSelection(role, e.target.value, selected);
            }}>
              <option value="" disabled>{ru ? "Выберите область" : "Choose scope"}</option>
              <option value="*">{ru ? "Весь проект" : "Entire project"}</option>
              {resources.map(r => <option key={r.resource_id} value={r.resource_id}>{r.name}</option>)}
            </select>
          </label>
          {resourceStatus === "loading" && <p role="status">{ru ? "Загружаем ресурсы…" : "Loading resources…"}</p>}
          {resourceStatus === "ready" && !resources.length && <p role="status">{ru
            ? "Нет доступных активных ресурсов. Чтобы выбрать группу или канал, завершите подключение."
            : "No active resources are available. Finish connecting a group or channel to select it."}</p>}
          {(resource === "*" || (!resource && !resources.length)) && <p>{ru
            ? "При выборе «Весь проект» права действуют на все ресурсы проекта."
            : "“Entire project” applies the selected permissions to all project resources."}</p>}
          {resourceStatus === "error" && <p role="status">{ru ? "Не удалось загрузить ресурсы. Обновите команду." : "Could not load resources. Refresh the team."}</p>}
          {!replacement && available.includes("ticket.read") && <small>
            {teamInviteOptions(team, subject, "MODERATOR", "*").some(c => staffPermissions.has(c))
              ? (ru ? "Для исполнителя выберите «Модератор» и «Весь проект». Отметьте чтение обращений, затем проверку и ответы, если доступны."
                : "For a ticket handler, choose Moderator and Entire project. Select Read support tickets, then Review and Reply if available.")
              : (ru ? "Одного права на чтение обращений недостаточно для доступа к очереди команды."
                : "Read access alone does not grant access to the team’s ticket queue.")}
          </small>}
          </>}
          {step === 1 && [...groups].map(([task, caps], index) => (
            <details key={task} open={index === 0 || groups.size <= 2}>
              <summary style={summary}>
                {task} · {ru ? "выбрано" : "selected"} {caps.filter(c => selected.includes(c)).length}/{caps.length}
              </summary>
              {caps.map(c => (
                <label key={c} style={{ display: "flex", alignItems: "center", gap: 8, minHeight: 44, overflowWrap: "anywhere" }}>
                  <input type="checkbox" checked={selected.includes(c)}
                    onChange={e => updateSelection(role, resource,
                      e.target.checked ? [...selected, c] : selected.filter(x => x !== c))} />
                  {permissionName(c)}
                </label>
              ))}
            </details>
          ))}
        </fieldset>}
        {!work && step === 0 && <p>{ru ? "Для назначения администратора и передачи права выдавать доступ нужно отдельное согласование."
          : "Assigning an administrator or delegating access management requires separate approval."}</p>}
        {selected.length > 0 && <p style={{ overflowWrap: "anywhere" }}>
          <strong>{ru ? "Выбрано прав" : "Permissions selected"} · {selected.length}</strong>
          {" — "}{selected.map(permissionName).join(", ")}
        </p>}
        {message && <p role="status">{message}</p>}
        {step < 2 ? <button type="submit" className="r4-primary" disabled={!ready}>
          {ru ? "Продолжить" : "Continue"}</button> :
        <button className="r4-primary" disabled={waiting || unknown || !ready}>
          {pending?.challenge.enrolling
            ? (ru ? "Привязать устройство и создать код" : "Link device and create code")
            : pending ? (ru ? "Создать код приглашения" : "Create invitation code")
            : (ru ? "Проверить возможность приглашения" : "Check invitation availability")}
        </button>}
        {pending && <button type="button" disabled={waiting} onClick={() => review(undefined)}>
          {ru ? "Изменить" : "Edit"}
        </button>}
      </form>
  );
}

function CancelInvitation({ tenant, subject, invitation, done }: {
  tenant: string;
  subject: string;
  invitation: TeamInvitationItem;
  done: () => Promise<void>;
}) {
  const ru = useI18n().locale === "ru";
  const [pending, review] = useState<{
    request: ReturnType<typeof cancelInvitationRequest>;
    challenge: Awaited<ReturnType<typeof confirmDevice>>;
  }>();
  const [busy, wait] = useState(false);
  const [error, fail] = useState<"unknown" | "denied">();
  const live = useRef(false);
  const writing = useRef(false);
  useEffect(() => {
    live.current = true;
    return () => { live.current = false; };
  }, []);
  async function cancel() {
    if (writing.current || invitation.state !== "PENDING" || invitation.inviter_subject_id !== subject ||
        !(Date.parse(invitation.expires_at) > Date.now()) || error === "unknown") return;
    writing.current = true;
    wait(true);
    fail(undefined);
    let sent = false;
    try {
      if (!pending) {
        const request = cancelInvitationRequest(tenant, invitation.id, invitation.version);
        const device = await prepareDevice(subject, tenant);
        if (!live.current || !device.saved) throw Error();
        const challenge = await confirmDevice(device, cancelInvitationCommand, request);
        if (challenge.enrolling) throw Error();
        if (live.current) review({ request, challenge });
        return;
      }
      const { request, challenge } = pending;
      review(undefined);
      const proof = await proveDevice(challenge.device, cancelInvitationCommand, request,
        challenge.challenge, challenge.expires, () => live.current);
      if (!live.current || Date.now() >= challenge.expires) throw Error();
      sent = true;
      await cancelInvitation(request, proof);
      if (live.current) await done();
    } catch (err) {
      if (live.current) fail(sent && (!isApiError(err) || err.unknown || err.offline) ? "unknown" : "denied");
    } finally {
      writing.current = false;
      if (live.current) wait(false);
    }
  }
  return (
    <>
      <button className="r4-danger" disabled={busy || error === "unknown"} onClick={() => void cancel()}>
        {pending ? (ru ? "Подтвердить отмену" : "Confirm cancellation")
          : (ru ? "Отменить приглашение" : "Cancel invitation")}
      </button>
      {pending && <button disabled={busy} onClick={() => review(undefined)}>
        {ru ? "Оставить приглашение" : "Keep invitation"}
      </button>}
      {error && <p role="status">{error === "unknown"
        ? messages[ru ? "ru" : "en"].unknown
        : (ru ? "Не удалось подтвердить отмену. Обновите команду." : "Cancellation not confirmed. Refresh the team.")}</p>}
    </>
  );
}

type Replacement = {
  work?: true;
  recipient: string;
  role: string;
  scope: string;
  capabilities: string[];
};

function MemberAccess({ team, member, subject, resources, done }: {
  team: TeamListResult;
  member: TeamMemberItem;
  subject: string;
  resources: ManagedResourceItem[];
  done: (next?: Replacement, work?: boolean) => Promise<void>;
}) {
  const { locale } = useI18n();
  const ru = locale === "ru";
  const [mode, change] = useState<"role" | "limit" | "remove">();
  const [scope, pick] = useState("*");
  const [caps, select] = useState([...member.capabilities]);
  const [busy, wait] = useState(false);
  const [error, fail] = useState<"unknown" | "denied">();
  const [pending, review] = useState<{
    request: ReturnType<typeof revokeRequest>;
    challenge: Awaited<ReturnType<typeof confirmDevice>>;
  }>();
  const live = useRef(false);
  const writing = useRef(false);
  useEffect(() => {
    live.current = true;
    return () => { live.current = false; };
  }, []);
  const additions = member.grants.filter(g => g.work_access === true);
  const work = additions.length === 1;
  if (additions.length && (!work || !team.project_id.startsWith("ft-project-") ||
      member.role_label !== "MEMBER" || member.grants.length !== 2 ||
      member.grants.some(g => g.resource_id !== null || g.delegable !== false) ||
      member.grants[0].grant_id === member.grants[1].grant_id)) return null;
  const grant = work ? additions[0] : member.grants[0];
  const allowed = teamInviteOptions(team, subject);
  if (!allowed.length || member.state !== "ACTIVE" || member.subject_id === subject ||
      !["MEMBER", "MODERATOR"].includes(member.role_label) || (!work && member.grants.length !== 1) ||
      !grant.grant_id || grant.delegable !== false || !Number.isSafeInteger(grant.version) ||
      grant.version < 1 || member.capabilities.includes("capability.delegate")) return null;

  // A team row only describes the exact project permissions for a single
  // project grant. Never turn an opaque resource grant into project rights.
  // Replacement revokes first. Staff permissions cannot follow a role or scope change.
  const hasStaffPermissions = member.capabilities.some(c => staffPermissions.has(c));
  const replaceable = !work && !hasStaffPermissions && grant.resource_id === null && /^subj-tg-[1-9][0-9]{0,15}$/.test(member.subject_id) &&
    member.capabilities.length > 0 && member.capabilities.every(c => allowed.includes(c) && rights[c]);
  const other = member.role_label === "MEMBER" ? "MODERATOR" : "MEMBER";
  const valid = mode === "remove" || (replaceable && (mode === "role" ||
    (mode === "limit" && caps.length > 0 && (scope === "*" ? caps.length < member.capabilities.length :
      resources.some(r => r.resource_id === scope)))));
  function revokeRequest() {
    return {
      request_id: newRequestId("cap-rev"), idempotency_key: newIdempotencyKey("cap-rev"),
      scope: { kind: "TENANT", tenant_id: team.project_id }, expected_version: grant.version,
      input: { target_kind: "CAPABILITY", capability_grant_id: grant.grant_id,
        reason: mode === "role" ? "Replace role" : mode === "limit" ? "Restrict access" : "Remove access" },
    };
  }
  async function revoke() {
    if (!valid || writing.current || error === "unknown") return;
    writing.current = true;
    wait(true);
    fail(undefined);
    let sent = false;
    try {
      if (!pending) {
        const request = revokeRequest();
        const device = await prepareDevice(subject, team.project_id);
        if (!device.saved || !live.current) throw Error();
        const challenge = await confirmDevice(device, cancelInvitationCommand, request);
        if (challenge.enrolling) throw Error();
        if (live.current) review({ request, challenge });
        return;
      }
      const { request, challenge } = pending;
      review(undefined);
      const proof = await proveDevice(challenge.device, cancelInvitationCommand, request,
        challenge.challenge, challenge.expires, () => live.current);
      if (!live.current || !proof || Date.now() >= challenge.expires) throw Error();
      sent = true;
      const { result } = await callContract<CapabilityRevokeResult>(cancelInvitationCommand,
        { ...request, security_references: { proof_id: proof } }, { mutation: true });
      if (result.target_kind !== "CAPABILITY" || result.state !== "REVOKED" ||
          result.id !== grant.grant_id || result.version !== grant.version + 1) throw Error();
      if (live.current) await done(mode === "remove" ? undefined : {
        recipient: member.subject_id, role: mode === "role" ? other : member.role_label,
        scope: mode === "role" ? "*" : scope,
        capabilities: mode === "role" ? [...member.capabilities] : caps,
      }, work);
    } catch (err) {
      if (live.current) fail(sent && (!isApiError(err) || err.offline || err.unknown) ? "unknown" : "denied");
    } finally {
      writing.current = false;
      if (live.current) wait(false);
    }
  }
  return <div style={stack}>
    {work && <p>{ru
      ? "Чтобы изменить рабочие права, отзовите их и отправьте участнику новое приглашение."
      : "To change work permissions, revoke them and send the member a new invitation."}</p>}
    {!mode ? <>
      {hasStaffPermissions && <small>{ru
        ? "Для этих прав поддержки смена роли и области доступа недоступна. Отзыв снимет указанные права."
        : "Role and scope changes are unavailable for these support permissions. Revoking removes the listed permissions."}</small>}
      {replaceable && <button onClick={() => change("role")}>{ru ? "Сменить роль" : "Change role"}</button>}
      {replaceable && (member.capabilities.length > 1 || resources.length > 0) &&
        <button onClick={() => change("limit")}>{ru ? "Ограничить доступ" : "Restrict access"}</button>}
      <button className="r4-danger" onClick={() => change("remove")}>{work ? (ru ? "Отозвать только рабочие права" : "Revoke work permissions only") : (ru ? "Отозвать доступ" : "Revoke access")}</button>
    </> : <>
      <p><strong>{ru ? "Будут отозваны" : "Will be revoked"} · {member.subject_id.replace(/^subj-tg-/, "Telegram № ")}</strong>
        {" — "}{work ? (ru ? "Только дополнительные рабочие права" : "Additional work access only") :
          grant.resource_id ? (resources.find(r => r.resource_id === grant.resource_id)?.name ?? (ru ? "Доступ к ресурсу" : "Resource access")) :
          member.capabilities.map(c => rights[c]?.[locale] ?? c).join(", ")}</p>
      {mode === "role" && <p>{ru ? "Новая роль" : "New role"} · {roles[other][locale]}</p>}
      {mode === "limit" && <fieldset style={stack} disabled={busy || !!pending || error === "unknown"}>
        <legend>{ru ? "Оставить права" : "Keep permissions"}</legend>
        {member.capabilities.map(c => <label key={c}>
          <input type="checkbox" checked={caps.includes(c)} onChange={e =>
            select(e.target.checked ? [...caps, c] : caps.filter(v => v !== c))} />
          {rights[c][locale]}
        </label>)}
        <label>{ru ? "Ограничить область" : "Limit scope"}
          <select value={scope} onChange={e => pick(e.target.value)}>
            <option value="*">{messages[locale].wholeProject}</option>
            {resources.map(r => <option key={r.resource_id} value={r.resource_id}>{r.name}</option>)}
          </select>
        </label>
      </fieldset>}
      <p>{work ? (ru ? "Будут отозваны только рабочие права. Членство и доступ к своим обращениям сохранятся."
        : "Only work permissions will be revoked. Membership and access to personal tickets remain.") :
        ru ? "После подтверждения участник сразу потеряет доступ к проекту." :
        "The member will lose project access immediately after confirmation."}</p>
      {mode !== "remove" && <p>{ru ?
        "Затем отправьте новое приглашение. Доступ восстановится только после принятия нового кода." :
        "Then send a new invitation. Access resumes only after the new code is accepted."}</p>}
      <button className="r4-danger" disabled={busy || !valid || error === "unknown"} onClick={() => void revoke()}>
        {pending && work ? (ru ? "Подтвердить отзыв рабочих прав" : "Confirm work permission revocation")
          : pending ? (ru ? "Подтвердить отзыв" : "Confirm revocation") : (ru ? "Проверить устройство" : "Check device")}
      </button>
      <button disabled={busy || error === "unknown"} onClick={() => { review(undefined); change(undefined); fail(undefined); }}>
        {ru ? "Назад" : "Back"}
      </button>
      {error && <p role="alert">{error === "unknown" ? messages[locale].unknown :
        ru ? "Не удалось подтвердить отзыв. Обновите команду." : "Revocation not confirmed. Refresh the team."}</p>}
    </>}
  </div>;
}
