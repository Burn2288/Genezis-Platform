import { useEffect, useRef, useState } from "react";
import { isApiError } from "../api/client";
import { bindDevice, prepareDevice, confirmDevice, proveDevice } from "../api/ftConnection";
import { acceptCapability, listTeam, teamInviteOptions, teamInviteCommand, teamInviteRequest, submitTeamInvite } from "../api/management";
import type { TeamInvitationItem, TeamListResult } from "../api/types";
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
export function TeamPersonal(props: TeamViewProps) {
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


function Roster({
  tenantId,
  subject,
  name,
  onAuthorityRefresh,
}: TeamViewProps & { subject: string; name: string }) {
  const { locale } = useI18n();
  const copy = messages[locale];
  const role = (key: string) => roles[key]?.[locale] ?? roles.MEMBER[locale];
  const label = (cap: string) => rights[cap]?.[locale] ?? copy.otherPermission;
  const [team, setTeam] = useState<TeamListResult>();
  const [sentInvite, setSentInvite] = useState(false);
  const [byCode, setByCode] = useState(false);
  const [busy, setBusy] = useState(true);
  const [notice, setNotice] = useState<Notice[]>([]);
  const [now, setNow] = useState(Date.now);
  const seq = useRef(0);
  const writing = useRef(false);
  async function refresh(accepted = false) {
    const request = ++seq.current;
    setBusy(true);
    setSentInvite(false);
    const messagesAfterAccept: Notice[] = accepted ? ["accepted"] : [];
    setNotice(messagesAfterAccept);
    setByCode(false);
    try {
      const { result } = await listTeam(tenantId);
      if (request !== seq.current) return;
      if (result.project_id !== tenantId) throw new Error();
      setTeam(result);
      setNow(Date.now());
    } catch (err) {
      if (request !== seq.current) return;
      setTeam(undefined);
      const denied = isApiError(err) && err.httpStatus === 403;
      setByCode(!accepted && denied);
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
      const { result } = await acceptCapability({
        tenant_id: tenantId,
        invitation_id: typeof i === "string" ? i.trim() : i.id,
        expected_version: typeof i === "string" ? 1 : i.version,
      });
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
    await refresh(true);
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
            : (states[i.state]?.[locale] ?? states.EXPIRED[locale])}
        </p>
        {active(i) && (
          <>
            <p>{i.resource_id ? copy.groupOnly : copy.wholeProject}</p>
            <p>{i.capabilities.map(label).join(" · ")}</p>
            {!recipient && i.inviter_subject_id === subject && (
              <p style={{ overflowWrap: "anywhere" }}>{copy.code} · {i.id}</p>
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
  return (
    <>
      <div style={row}>
        <h1>{copy.title}</h1>
        <div className="at-tabs">
          <button disabled={busy} onClick={() => { if (!writing.current) void refresh(); }}>
            {copy.refresh}
          </button>
        </div>
      </div>
      <p>{name}</p>
      {notice.length > 0 && (
        <p role="status">{notice.map((key) => copy[key]).join(" ")}</p>
      )}
      {busy && !team && (
        <p role="status">{writing.current ? copy.accepting : copy.loading}</p>
      )}
      {byCode && (
        <form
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
          <label>
            {copy.code}
            <input name="code" required maxLength={128} autoComplete="off" />
          </label>
          <button>{copy.acceptCode}</button>
        </form>
      )}
      {team && (
        <>
          {mine.length > 0 && (
            <section className="at-box" style={stack}>
              <h2>{copy.incoming}</h2>
              {mine.map(invitation)}
            </section>
          )}
          <section className="at-box" style={stack}>
            <h2 style={{ margin: 0 }}>
              {copy.members} · {team.members.length}
            </h2>
            {!team.members.length && <p>{copy.empty}</p>}
            {team.members.map((m) => (
              <details key={m.subject_id}>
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
                      {role(m.role_label)}
                    </span>
                  </span>
                  <span style={{ color: "var(--accent-primary)" }}>
                    {copy.permissions}
                  </span>
                </summary>
                {m.capabilities.length ? (
                  <ul style={{ margin: 0, paddingLeft: 20, lineHeight: 1.7 }}>
                    {m.capabilities.map((k) => (
                      <li key={k}>{label(k)}</li>
                    ))}
                  </ul>
                ) : (
                  <p>{copy.none}</p>
                )}
              </details>
            ))}
          </section>
          {sentInvite && <p role="status">{locale === "ru"
            ? "Приглашение отправлено. Права появятся после принятия."
            : "Invitation sent. Permissions take effect after acceptance."}</p>}
          {!busy && teamInviteOptions(team, subject).length > 0 && (
            <TeamInvite team={team} subject={subject} lock={value => {
              writing.current = value;
            }} sent={async () => {
              await refresh();
              setSentInvite(true);
            }} />
          )}
          {sent.length > 0 && (
            <section className="at-box" style={stack}>
              <h2>{copy.pending}</h2>
              {sent.map(invitation)}
            </section>
          )}
          {history.length > 0 && (
            <details className="at-box">
              <summary style={summary}>
                {copy.history} · {history.length}
              </summary>
              {history.map(invitation)}
            </details>
          )}
        </>
      )}
    </>
  );
}

function TeamInvite({ team, subject, lock, sent }: {
  team: TeamListResult;
  subject: string;
  lock: (value: boolean) => void;
  sent: () => Promise<void>;
}) {
  const { locale } = useI18n();
  const ru = locale === "ru";
  const [number, change] = useState("");
  const [role, choose] = useState("MEMBER");
  const [selected, select] = useState<string[]>([]);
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
  const recipient = "subj-tg-" + number;
  const existing = team.members.some(m => m.subject_id === recipient && m.state === "ACTIVE");
  const options = teamInviteOptions(team, subject);
  async function submit() {
    if (running.current || unknown || existing) return;
    running.current = true;
    lock(true);
    wait(true);
    report("");
    let sending = false;
    try {
      if (!pending) {
        const request = teamInviteRequest(team, subject, recipient, role, selected);
        const device = await prepareDevice(subject, team.project_id);
        if (!live.current) return;
        const challenge = await confirmDevice(device, teamInviteCommand, request);
        if (live.current) review({ request, challenge });
        return;
      }
      const { request, challenge } = pending;
      review(undefined);
      if (Date.now() >= challenge.expires) throw Error();
      if (challenge.enrolling) {
        await bindDevice(challenge.device);
        if (!live.current) return;
      }
      const proof = await proveDevice(challenge.device, teamInviteCommand, request,
        challenge.challenge, challenge.expires, () => live.current);
      if (!live.current) return;
      if (Date.now() >= challenge.expires) throw Error();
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
  return (
    <details className="at-box">
      <summary style={summary}>{ru ? "Роль и права нового участника" : "New member role and permissions"}</summary>
      <form style={stack} onSubmit={e => { e.preventDefault(); void submit(); }}>
        <p>{ru ? "Роль не даёт прав. Выбранные права начнут действовать после принятия приглашения."
          : "Roles grant no permissions. Selected permissions apply after acceptance."}</p>
        <fieldset disabled={waiting || unknown || !!pending} style={stack}>
          <label>{ru ? "Номер пользователя Telegram" : "Telegram user ID"}
            <input required inputMode="numeric" pattern="[1-9][0-9]{0,15}" maxLength={16}
              autoComplete="off" value={number} onChange={e => change(e.target.value)} />
          </label>
          {existing && <p>{ru ? "Уже в команде" : "Already on the team"}</p>}
          <label>{ru ? "Роль" : "Role"}
            <select value={role} onChange={e => choose(e.target.value)}>
              {["MEMBER", "MODERATOR"].map(r => <option key={r} value={r}>{roles[r][locale]}</option>)}
            </select>
          </label>
          {options.map(c => (
            <label key={c}>
              <input type="checkbox" disabled={c === "capability.delegate"} checked={selected.includes(c)}
                onChange={e => select(e.target.checked ? [...selected, c] : selected.filter(x => x !== c))} />
              {rights[c][locale]}
            </label>
          ))}
        </fieldset>
        <p>{ru ? "Для назначения администратора и передачи права выдавать доступ нужно отдельное согласование."
          : "Assigning an administrator or delegating access management requires separate approval."}</p>
        {message && <p role="status">{message}</p>}
        <button disabled={waiting || unknown || existing || !selected.length || !number}>
          {pending?.challenge.enrolling
            ? (ru ? "Привязать устройство и отправить" : "Link device and send")
            : pending ? (ru ? "Подтвердить и отправить" : "Confirm and send")
            : (ru ? "Проверить возможность приглашения" : "Check invitation availability")}
        </button>
        {pending && <button type="button" disabled={waiting} onClick={() => review(undefined)}>
          {ru ? "Изменить" : "Edit"}
        </button>}
      </form>
    </details>
  );
}
