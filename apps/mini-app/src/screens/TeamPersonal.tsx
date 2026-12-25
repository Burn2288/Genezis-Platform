import { useEffect, useRef, useState } from "react";
import { isApiError } from "../api/client";
import { acceptCapability, listTeam } from "../api/management";
import type { TeamInvitationItem, TeamListResult } from "../api/types";
import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";
import type { TeamViewProps } from "./TeamView";

const rights: Record<string, string> = {
  "project.read": "Смотреть проект",
  "team.read": "Смотреть команду",
  "capability.delegate": "Выдавать и отзывать права",
  "binding.read": "Смотреть подключение бота",
  "binding.manage": "Управлять подключением бота",
  "binding.custody.status.read": "Проверять статус ключа бота",
  "operation.read": "Смотреть операции",
  "operation.self": "Смотреть свои операции",
  "form.publish": "Публиковать анкеты",
  "access.manage": "Управлять доступом",
  "moderation.restrict": "Ограничивать участников",
  "ticket.read": "Читать обращения",
  "ticket.self": "Работать со своими обращениями",
  "appeal.review": "Рассматривать жалобы",
  "data.export": "Выгружать данные",
  "diagnostics.read": "Проверять работу проекта",
  "ticket.assign": "Назначать исполнителя",
  "ticket.review": "Проверять обращения",
  "ticket.reply": "Отвечать на обращения",
  "ticket.escalate": "Передавать обращения",
  "ticket.resolve": "Решать обращения",
  "ticket.close": "Закрывать обращения",
  "ticket.reopen": "Открывать обращения повторно",
  "support.availability": "Смотреть график поддержки",
  "submission.self_or_privacy_agent": "Работать с личными данными заявок",
};
const roles: Record<string, string> = {
  OWNER: "Владелец",
  ADMIN: "Администратор",
  MODERATOR: "Модератор",
  MEMBER: "Участник",
};
const states: Record<string, string> = {
  ACCEPTED: "Принято",
  REVOKED: "Отозвано",
  EXPIRED: "Срок истёк",
};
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
const identity = (id: string) =>
  /^subj-tg-\d+$/.test(id) ? "Telegram № " + id.slice(8) : "Участник проекта";
const label = (cap: string) => rights[cap] ?? "Другое право проекта";
export function TeamPersonal(props: TeamViewProps) {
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
    return (
      <p role="status">Выберите активный проект, чтобы увидеть команду.</p>
    );
  }
  return <Roster {...props} subject={session.subjectId} name={project.name} />;
}

// Telegram sessions cannot obtain the browser proof required for CR-12
// invite/revoke. A delegation right alone does not enable those actions.
function Roster({
  tenantId,
  subject,
  name,
  onAuthorityRefresh,
}: TeamViewProps & { subject: string; name: string }) {
  const [team, setTeam] = useState<TeamListResult>();
  const [byCode, setByCode] = useState(false);
  const [busy, setBusy] = useState(true);
  const [notice, setNotice] = useState("");
  const [now, setNow] = useState(Date.now);
  const seq = useRef(0);
  const writing = useRef(false);
  async function refresh(message = "") {
    const request = ++seq.current;
    setBusy(true);
    setNotice(message);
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
      setByCode(!message && isApiError(err) && err.httpStatus === 403);
      setNotice(
        message +
          " " +
          (isApiError(err) && err.httpStatus === 403
            ? "Нет доступа к команде."
            : "Не удалось загрузить команду."),
      );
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
    setNotice("");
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
        setNotice(
          !isApiError(err) || err.unknown || err.offline
            ? "Результат неизвестен. Обновите команду перед повтором."
            : "Не удалось принять приглашение. Обновите команду.",
        );
        setBusy(false);
      }
      return;
    } finally {
      writing.current = false;
    }
    if (request !== seq.current) return;
    await refresh("Приглашение принято.");
    if (seq.current === request + 1) {
      try {
        await onAuthorityRefresh?.();
      } catch {
        // The host reports authority refresh failures.
      }
    }
  }

  const person = (id: string) => (id === subject ? "Вы" : identity(id));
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
            ? (active(i) ? "Вас приглашает " : "Отправитель · ") +
              person(i.inviter_subject_id)
            : person(i.recipient_subject_id)}
        </strong>
        <p>
          {roles[i.role_label] ?? "Участник"} ·{" "}
          {active(i)
            ? "До " +
              new Date(i.expires_at).toLocaleString("ru-RU", {
                dateStyle: "short",
                timeStyle: "short",
              })
            : (states[i.state] ?? "Срок истёк")}
        </p>
        {active(i) && (
          <>
            <p>{i.resource_id ? "Только для группы" : "Весь проект"}</p>
            <p>{i.capabilities.map(label).join(" · ")}</p>
            {recipient && (
              <button disabled={busy} onClick={() => void accept(i)}>
                Принять приглашение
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
        <h1>Команда</h1>
        <div className="at-tabs">
          <button disabled={busy} onClick={() => void refresh()}>
            Обновить
          </button>
        </div>
      </div>
      <p>{name}</p>
      {notice && <p role="status">{notice}</p>}
      {busy && !team && (
        <p role="status">
          {writing.current ? "Принимаем приглашение…" : "Загружаем команду…"}
        </p>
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
            Код приглашения
            <input name="code" required maxLength={128} autoComplete="off" />
          </label>
          <button>Принять по коду</button>
        </form>
      )}
      {team && (
        <>
          {mine.length > 0 && (
            <section className="at-box" style={stack}>
              <h2>Входящие приглашения</h2>
              {mine.map(invitation)}
            </section>
          )}
          <section className="at-box" style={stack}>
            <h2 style={{ margin: 0 }}>Участники · {team.members.length}</h2>
            {!team.members.length && <p>В команде пока никого нет.</p>}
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
                    {(roles[m.role_label] ?? "У")[0]}
                  </span>
                  <span style={{ flex: 1 }}>
                    <strong>{person(m.subject_id)}</strong>
                    <br />
                    <span style={{ color: "var(--ink-secondary)" }}>
                      {roles[m.role_label] ?? "Участник"}
                    </span>
                  </span>
                  <span style={{ color: "var(--accent-primary)" }}>Права</span>
                </summary>
                {m.capabilities.length ? (
                  <ul style={{ margin: 0, paddingLeft: 20, lineHeight: 1.7 }}>
                    {m.capabilities.map((k) => (
                      <li key={k}>{label(k)}</li>
                    ))}
                  </ul>
                ) : (
                  <p>Нет активных прав</p>
                )}
              </details>
            ))}
          </section>
          {sent.length > 0 && (
            <section className="at-box" style={stack}>
              <h2>Ожидают ответа</h2>
              {sent.map(invitation)}
            </section>
          )}
          {history.length > 0 && (
            <details className="at-box">
              <summary style={summary}>
                История приглашений · {history.length}
              </summary>
              {history.map(invitation)}
            </details>
          )}
        </>
      )}
    </>
  );
}
