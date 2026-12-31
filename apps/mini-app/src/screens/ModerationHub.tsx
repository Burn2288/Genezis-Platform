import { useEffect, useState } from "react";
import { callContract, newIdempotencyKey, newRequestId } from "../api/client";
import { R3Icon } from "../components/R3";
import { moderationPages, type ModerationPage } from "../router";
import { PersonalModerationView } from "./ModerationView";
import { TeamPersonal } from "./TeamPersonal";
import "./ModerationHub.css";

type Props = {
  page?: ModerationPage;
  project: string;
  community: string;
  actor: string;
  locale: "ru" | "en";
  navigate: (page?: ModerationPage) => void;
  support: () => void;
  refresh: () => Promise<void>;
};
const pages = {
  staff: [
    "team",
    "Модераторы",
    "Moderators",
    "Сотрудники и приглашения",
    "Staff and invitations",
  ],
  ranks: [
    "shield",
    "Ранги и полномочия",
    "Ranks and permissions",
    "Действия и сроки",
    "Actions and limits",
  ],
  commands: [
    "bot",
    "Доступные команды",
    "Available commands",
    "Доступ по рангам",
    "Access by rank",
  ],
  violations: [
    "bell",
    "Нарушения",
    "Violations",
    "События для разбора",
    "Events to review",
  ],
  restrictions: [
    "set",
    "Действующие ограничения",
    "Active restrictions",
    "Меры в группе",
    "Group measures",
  ],
  appeals: [
    "chat",
    "Жалобы и апелляции",
    "Reports and appeals",
    "Обращения в поддержку",
    "Support tickets",
  ],
  history: [
    "log",
    "История действий",
    "Activity history",
    "Ранги и ограничения",
    "Ranks and restrictions",
  ],
};
const actions = {
  warn: ["Предупредить", "Warn"],
  del: ["Удалить сообщение", "Delete a message"],
  mute: ["Ограничить сообщения", "Mute"],
  unmute: ["Снять ограничение", "Unmute"],
  kick: ["Исключить", "Remove member"],
  ban: ["Заблокировать", "Ban"],
  unban: ["Разблокировать", "Unban"],
};
type Command = keyof typeof actions;
const commands = Object.keys(actions) as Command[];
type Rank = {
  name: string;
  description: string;
  commands: Command[];
  mute_seconds: number;
  ban_seconds: number;
};
type Person = {
  id: string;
  subject: string;
  epoch: number;
  level: number;
  groups: string[];
};
type Snapshot = {
  version: number;
  edit: boolean;
  team: boolean;
  templates: Rank[];
  enabled: Command[];
  staff: Person[];
  groups: { id: string; name: string }[];
  history: {
    at: number;
    actor: string;
    event: { level: number; subject?: string; affected?: number };
  }[];
};
type Change =
  | { kind: "Assign"; id: string; epoch: number; level: number }
  | { kind: "Template"; level: number; rank: Rank; affected: number };
const scope = (project: string) => ({ kind: "TENANT", tenant_id: project });
const english: Record<string, string> = {
  Помощник: "Assistant",
  Модератор: "Moderator",
  "Старший модератор": "Senior moderator",
  "Предупреждения и удаление сообщений": "Warnings and message removal",
  "Порядок в группе и временные ограничения":
    "Group moderation and temporary restrictions",
  "Разбор сложных случаев и блокировки": "Escalated cases and bans",
};
export function ModerationHub(props: Props) {
  const { page, project, actor, community, locale, navigate } = props;
  const ru = locale === "ru";
  const t = (a: string, b: string) => (ru ? a : b);
  const title = t("Модерация", "Moderation");
  const [data, show] = useState<Snapshot>();
  const [revision, reload] = useState(0);
  const [failed, fail] = useState(false);
  const [busy, lock] = useState(false);
  const [notice, report] = useState<"saved" | "unknown">();
  const [group, select] = useState("");
  const [roster, open] = useState<
    "members" | "invites" | "invite" | "history"
  >();
  const [level, choose] = useState(1);
  const [choices, setChoices] = useState<Record<string, number>>({});
  const [draft, edit] = useState<Rank>();
  useEffect(() => {
    if (!page || page === "appeals" || !project || !community || !actor) return;
    const controller = new AbortController();
    const signal = controller.signal;
    show(undefined);
    setChoices({});
    fail(false);
    edit(undefined);
    void callContract<Snapshot>(
      "CR-08.moderation.ranks.read.v1",
      { request_id: newRequestId(), scope: scope(project), input: {} },
      { mutation: false, signal },
    )
      .then(({ result }) => {
        if (!signal.aborted) {
          show(result);
          select((old) =>
            result.groups.some((g) => g.id === old)
              ? old
              : (result.groups[0]?.id ?? ""),
          );
        }
      })
      .catch(() => {
        if (!signal.aborted) fail(true);
      });
    return () => controller.abort();
  }, [actor, community, project, page, revision]);
  async function save(input: Change) {
    if (!data?.edit || busy) return;
    lock(true);
    report(undefined);
    try {
      await callContract(
        "CR-08.moderation.ranks.set.v1",
        {
          request_id: newRequestId(),
          scope: scope(project),
          input,
          idempotency_key: newIdempotencyKey(),
          expected_version: data.version,
        },
        { mutation: true },
      );
      report("saved");
    } catch {
      report("unknown");
    } finally {
      lock(false);
      reload((n) => n + 1);
    }
  }
  if (!project || !community || !actor)
    return <p role="status">{t("Выберите проект.", "Select a project.")}</p>;
  if (!page)
    return (
      <section className="mod85">
        <h1>{title}</h1>
        <nav className="mod85-grid" aria-label={title}>
          {moderationPages.map((key) => {
            const [icon, a, b, info, detail] = pages[key];
            return (
              <button key={key} type="button" onClick={() => navigate(key)}>
                <R3Icon name={icon} size={23} />
                <strong>{t(a, b)}</strong>
                <small>{t(info, detail)}</small>
              </button>
            );
          })}
        </nav>
      </section>
    );
  const name = (n: number) =>
    n === 5
      ? t("Владелец", "Owner")
      : n === 4
        ? t("Администратор", "Administrator")
        : local(data?.templates[n - 1]?.name ?? "");
  function local(value: string) {
    return ru || !Object.hasOwn(english, value) ? value : english[value];
  }
  const rank = draft ?? data?.templates[level - 1];
  const affected = data?.staff.filter((m) => m.level === level).length ?? 0;
  const list = (items: Command[]) => items.map((c) => "/" + c).join(" ") || "—";
  const live = (r: Rank) => r.commands.filter((c) => data?.enabled.includes(c));
  const label = (m: Person) =>
    m.groups
      .map((id) => data?.groups.find((g) => g.id === id)?.name || id)
      .join(", ") || t("Нет доступа к мерам", "No moderation access");
  const pageTitle = pages[page][ru ? 1 : 2];
  return (
    <section className="mod85">
      <h1><button type="button" data-r4-back className="r4-back r7-back"
        aria-label={title} onClick={() => navigate()}>‹</button>{pageTitle}</h1>
      {notice === "saved" && <p role="status">{t("Сохранено.", "Saved.")}</p>}
      {notice === "unknown" && (
        <p role="alert">
          {t(
            "Сохранение не подтверждено. Сверьте данные перед повтором.",
            "Save unconfirmed. Check the latest values before retrying.",
          )}
        </p>
      )}
      {page === "appeals" ? (
        <article>
          <p>
            {t(
              "Откройте поддержку проекта, чтобы подать жалобу или обжаловать ограничение. Сотрудникам с соответствующими правами доступна очередь обращений.",
              "Open project support to submit a report or appeal a restriction. Authorized staff can review the ticket queue.",
            )}
          </p>
          <button className="btn btn-primary" onClick={props.support}>
            {t("Открыть обращения", "Open tickets")}
          </button>
        </article>
      ) : failed ? (
        <div role="alert">
          {t(
            "Не удалось загрузить раздел. Проверьте подключение и права в проекте.",
            "Could not load this section. Check your connection and project access.",
          )}{" "}
          <button className="btn" onClick={() => reload((n) => n + 1)}>
            {t("Повторить", "Retry")}
          </button>
        </div>
      ) : !data ? (
        <p role="status">{t("Загрузка…", "Loading…")}</p>
      ) : (
        <>
          {page === "staff" && (
            <>
              {data.team && (
                <div className="row-wrap">
                  {data.edit && (
                    <button
                      className="btn btn-primary"
                      onClick={() => open("invite")}
                    >
                      + {t("Добавить модератора", "Add moderator")}
                    </button>
                  )}
                  <button
                    className="btn btn-secondary"
                    onClick={() => open("invites")}
                  >
                    {t("Ожидающие приглашения", "Pending invitations")}
                  </button>
                  <button
                    className="btn btn-secondary"
                    onClick={() => open("members")}
                  >
                    {t("Полномочия и отзыв", "Permissions and revocation")}
                  </button>
                  <button
                    className="btn btn-secondary"
                    onClick={() => open("history")}
                  >
                    {t("История команды", "Team history")}
                  </button>
                </div>
              )}
              {roster ? (
                <>
                  <button
                    className="btn"
                    onClick={() => {
                      open(undefined);
                      reload((n) => n + 1);
                    }}
                  >
                    {t("К списку модераторов", "Back to moderators")}
                  </button>
                  <TeamPersonal
                    key={roster}
                    moderationStart={roster}
                    tenantId={project}
                    communityId={community}
                    currentSubjectId={actor}
                    onAuthorityRefresh={props.refresh}
                  />
                </>
              ) : (
                data.staff.map((m) => (
                  <article key={m.id}>
                    <strong>
                      {m.subject} · {m.level <= 3 && m.level + " · "}
                      {name(m.level)}
                    </strong>
                    <span>
                      {t("Группы", "Groups")} · {label(m)}
                    </span>
                    {m.level <= 3 && (
                      <span>
                        {t("Команды ранга", "Rank commands")} ·{" "}
                        {m.groups.length
                          ? list(live(data.templates[m.level - 1]))
                          : "—"}
                      </span>
                    )}
                    {data.edit && m.level <= 3 && (
                      <form
                        onSubmit={(e) => {
                          e.preventDefault();
                          const next = Number(
                            new FormData(e.currentTarget).get("level"),
                          );
                          if (next !== m.level)
                            void save({
                              kind: "Assign",
                              level: next,
                              id: m.id,
                              epoch: m.epoch,
                            });
                        }}
                      >
                        <label>
                          {t("Новый ранг", "New rank")}{" "}
                          <select
                            name="level"
                            value={choices[m.id] ?? m.level}
                            onChange={(e) =>
                              setChoices({
                                ...choices,
                                [m.id]: Number(e.target.value),
                              })
                            }
                          >
                            {data.templates.map((_, i) => (
                              <option key={i} value={i + 1}>
                                {i + 1} · {name(i + 1)}
                              </option>
                            ))}
                          </select>
                        </label>
                        <button
                          disabled={
                            busy || (choices[m.id] ?? m.level) === m.level
                          }
                          className="btn btn-secondary"
                        >
                          {t(
                            "Изменить ранг одного сотрудника",
                            "Change rank for one staff member",
                          )}
                        </button>
                      </form>
                    )}
                  </article>
                ))
              )}
            </>
          )}
          {(page === "commands" || page === "ranks") && (
            <p>
              {t(
                "Включение команд задаётся в разделе «Команды бота». Перед выполнением сервер проверяет права сотрудника и бота, группу и ранг участника.",
                "Enable commands in Bot commands. The server checks staff and bot permissions, group and target rank before execution.",
              )}
            </p>
          )}
          {page === "commands" &&
            commands.map((c) => (
              <article key={c}>
                <strong>
                  /{c} · {actions[c][ru ? 0 : 1]}
                </strong>
                {data.enabled.includes(c)
                  ? data.templates
                      .map((r, i) =>
                        r.commands.includes(c) ? name(i + 1) : null,
                      )
                      .filter(Boolean)
                      .join(", ") || t("Ни один ранг", "No ranks")
                  : t("Отключено в проекте", "Disabled for this project")}
              </article>
            ))}
          {page === "ranks" && rank && (
            <>
              <div className="row-wrap">
                {data.templates.map((_, i) => (
                  <button
                    className="btn btn-secondary"
                    aria-pressed={level === i + 1}
                    key={i}
                    onClick={() => {
                      choose(i + 1);
                      edit(undefined);
                      report(undefined);
                    }}
                  >
                    {i + 1} · {name(i + 1)}
                  </button>
                ))}
              </div>
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  void save({ kind: "Template", level, rank, affected });
                }}
              >
                <fieldset disabled={!data.edit || busy}>
                  <legend>
                    {t("Ранг", "Rank")} {level}
                  </legend>
                  {(["name", "description"] as const).map((k) => (
                    <label key={k}>
                      {k === "name"
                        ? t("Название", "Name")
                        : t("Описание", "Description")}
                      <input
                        required
                        maxLength={k === "name" ? 48 : 240}
                        value={local(rank[k])}
                        onChange={(e) => edit({ ...rank, [k]: e.target.value })}
                      />
                    </label>
                  ))}
                  {commands.map((c) => (
                    <label key={c}>
                      <input
                        type="checkbox"
                        checked={rank.commands.includes(c)}
                        disabled={!data.enabled.includes(c)}
                        onChange={(e) =>
                          edit({
                            ...rank,
                            commands: e.target.checked
                              ? [...rank.commands, c]
                              : rank.commands.filter((x) => x !== c),
                          })
                        }
                      />{" "}
                      /{c} · {actions[c][ru ? 0 : 1]}{" "}
                      {!data.enabled.includes(c) &&
                        t("(отключено в проекте)", "(project disabled)")}
                    </label>
                  ))}
                  {(["mute", "ban"] as const).map(
                    (c) =>
                      rank.commands.includes(c) && (
                        <label key={c}>
                          /{c} · {t("Максимум в секундах", "Maximum seconds")}
                          <input
                            type="number"
                            required
                            min={60}
                            max={2592000}
                            value={rank[`${c}_seconds`] || ""}
                            onChange={(e) =>
                              edit({
                                ...rank,
                                [`${c}_seconds`]: Number(e.target.value),
                              })
                            }
                          />
                        </label>
                      ),
                  )}
                </fieldset>
                <strong>
                  {t("Включены для ранга", "Enabled for rank")} ·{" "}
                  {list(live(rank))}
                </strong>
                {data.team && (
                  <p>
                    {t("Изменения затронут сотрудников", "Staff affected")} ·{" "}
                    {affected}
                  </p>
                )}
                {data.edit ? (
                  <button className="btn btn-primary" disabled={busy || !draft}>
                    {t("Сохранить изменения", "Save changes")}
                  </button>
                ) : (
                  <p>
                    {t(
                      "Настройки рангов меняет владелец проекта.",
                      "Only the project owner can edit ranks.",
                    )}
                  </p>
                )}
              </form>
            </>
          )}
          {page === "history" && data.team && (
            <article>
              <strong>{t("Изменения рангов", "Rank changes")}</strong>
              {!data.history.length &&
                t("Изменений пока нет.", "No changes yet.")}
              {[...data.history].reverse().map(({ actor, at, event }, i) => (
                <p key={i}>
                  {new Date(at * 1000).toLocaleString(locale)} · {actor} ·{" "}
                  {event.subject ?? t("Шаблон", "Template")} → {event.level}{" "}
                  {event.affected != null &&
                    " · " + t("Сотрудников", "Staff") + " " + event.affected}
                </p>
              ))}
            </article>
          )}
          {(page === "violations" ||
            page === "restrictions" ||
            page === "history") &&
            (group ? (
              <>
                <label>
                  {t("Группа", "Group")}{" "}
                  <select
                    value={group}
                    onChange={(e) => select(e.target.value)}
                  >
                    {data.groups.map((g) => (
                      <option key={g.id} value={g.id}>
                        {g.name || g.id}
                      </option>
                    ))}
                  </select>
                </label>
                <PersonalModerationView
                  section={page}
                  projectId={project}
                  communityId={community}
                  subjectId={actor}
                  locale={locale}
                  resourceId={group}
                />
              </>
            ) : (
              <p>{t("Нет доступных групп.", "No accessible groups.")}</p>
            ))}
        </>
      )}
    </section>
  );
}
