import { useEffect, useState } from "react";
import { callContract, newRequestId } from "../api/client";
import { useSession } from "../state/sessionContext";

const labels = {
  "registry.read": "Просмотр реестра",
  "audit.read": "Просмотр истории",
};
const states = {
  active: "Действует",
  suspended: "Приостановлен",
  revoked: "Отозван",
};
const actions = {
  grant: "Назначить",
  change: "Изменить права",
  suspend: "Приостановить",
  resume: "Возобновить",
  revoke: "Отозвать",
};
type Operation = keyof typeof actions;
type Admin = {
  subject_id: string;
  rights: string[];
  status: keyof typeof states;
  version: number;
};
type Event = {
  seq: number;
  actor: string;
  target: string;
  operation: Operation;
  occurred_at: string;
  result: Admin;
};
type Context = {
  subject_id: string;
  global_owner: boolean;
  rights: string[];
  spaces: { kind: string; project_id?: string }[];
};
const validRights = (v: unknown): v is string[] =>
  Array.isArray(v) && v.every((x) => typeof x === "string");
const validAdmin = (a: Admin) =>
  a &&
  typeof a.subject_id === "string" &&
  Object.hasOwn(states, a.status) &&
  Number.isSafeInteger(a.version) &&
  a.version > 0 &&
  validRights(a.rights) &&
  a.rights.every((r) => Object.hasOwn(labels, r));
function message(error: unknown) {
  switch ((error as { httpStatus?: number })?.httpStatus) {
    case 401:
      return "Срок входа истёк. Откройте приложение снова.";
    case 403:
      return "Доступ не подтверждён. Проверьте свои права и идентификатор пользователя.";
    case 409:
      return "Запись уже изменилась. Загрузите актуальную версию.";
    case 400:
      return "Проверьте идентификатор и выбранные права.";
    default:
      return "Не удалось подтвердить результат. Обновите данные перед повторной попыткой.";
  }
}
async function request<T>(
  operation: string,
  params: Record<string, unknown> = {},
) {
  // The platform endpoint requires CSRF on reads too.
  return (
    await callContract<T>(
      "FT.platform.admin.v1",
      { request_id: newRequestId("platform"), operation, ...params },
      { mutation: true },
    )
  ).result;
}
export function usePlatform() {
  const session = useSession();
  const [context, set] = useState<Context | null>(null);
  const [error, fail] = useState("");
  const [revision, bump] = useState(0);
  const reload = () => {
    set(null);
    fail("");
    bump((n) => n + 1);
  };
  useEffect(() => {
    if (!session.authenticated || !session.operatorUI) return;
    let current = true;
    request<Context>("context")
      .then((c) => {
        if (
          !c ||
          c.subject_id !== session.subjectId ||
          typeof c.global_owner !== "boolean" ||
          !validRights(c.rights) ||
          !Array.isArray(c.spaces) ||
          !c.spaces.every((s) => s && typeof s.kind === "string") ||
          !c.spaces.some((s) => s.kind === "personal")
        )
          throw Error();
        if (current) set(c);
      })
      .catch((e) => {
        if (current) fail(message(e));
      });
    const visible = () => {
      if (document.visibilityState === "visible") reload();
    };
    document.addEventListener("visibilitychange", visible);
    return () => {
      current = false;
      document.removeEventListener("visibilitychange", visible);
    };
  }, [
    session.authenticated,
    session.operatorUI,
    session.subjectId,
    session.sessionId,
    revision,
  ]);
  const allowed =
    context?.spaces.some((s) => s.kind === "platform") &&
    context.rights.some((r) => Object.hasOwn(labels, r));
  return { context, allowed, error, reload };
}

export function Platform({
  context,
  leave,
  refresh,
}: {
  context: Context;
  leave: () => void;
  refresh: () => void;
}) {
  const session = useSession();
  const owner =
    context.global_owner &&
    session.sessionOwner &&
    context.rights.includes("registry.manage");
  const registry = context.rights.includes("registry.read");
  const audit = context.rights.includes("audit.read");
  const [history, showHistory] = useState(!registry);
  const [admins, setAdmins] = useState<Admin[]>([]);
  const [events, setEvents] = useState<Event[]>([]);
  const [busy, loading] = useState(true);
  const [error, fail] = useState("");
  const [notice, notify] = useState("");
  const [more, setMore] = useState(false);
  const [edit, select] = useState<{ op: Operation; row?: Admin } | null>(null);
  const [target, identify] = useState("");
  const [rights, choose] = useState<string[]>([]);
  async function load(log: boolean, before?: number) {
    loading(true);
    fail("");
    select(null);
    showHistory(log);
    try {
      if (log && audit) {
        const rows = await request<Event[]>("audit", before ? { before } : {});
        if (
          !Array.isArray(rows) ||
          !rows.every(
            (e) =>
              Number.isSafeInteger(e.seq) &&
              typeof e.target === "string" &&
              typeof e.actor === "string" &&
              Object.hasOwn(actions, e.operation) &&
              Number.isFinite(Date.parse(e.occurred_at)) &&
              validAdmin(e.result),
          )
        )
          throw Error();
        setEvents((old) => (before ? [...old, ...rows] : rows));
        setMore(rows.length === 100);
      } else if (!log && registry) {
        const result = await request<{ admins: Admin[]; owner_id: string }>(
          "list",
        );
        if (
          !Array.isArray(result.admins) ||
          !result.admins.every(validAdmin) ||
          (owner && result.owner_id !== context.subject_id)
        )
          throw Error();
        setAdmins(result.admins);
      }
    } catch (e) {
      fail(message(e));
    } finally {
      loading(false);
    }
  }
  useEffect(() => {
    void load(!registry);
  }, []);
  function start(op: Operation, row?: Admin) {
    select({ op, row });
    identify(row?.subject_id ?? "");
    choose(row?.rights ?? []);
    notify("");
  }
  const permissions = edit?.op === "grant" || edit?.op === "change";
  const id = target.trim();
  const duplicate = !edit?.row && admins.some((a) => a.subject_id === id);
  async function save() {
    if (
      !owner ||
      !edit ||
      busy ||
      !id ||
      duplicate ||
      id === context.subject_id ||
      (permissions && !rights.length)
    )
      return;
    loading(true);
    try {
      const version = edit.row?.version ?? 0;
      const updated = await request<Admin>(edit.op, {
        target_id: id,
        expected_version: version,
        ...(permissions ? { rights } : {}),
      });
      if (
        !validAdmin(updated) ||
        updated.subject_id !== id ||
        updated.version !== version + 1
      )
        throw Error();
      setAdmins((old) => [updated, ...old.filter((a) => a.subject_id !== id)]);
      select(null);
      notify("Изменения сохранены.");
    } catch (e) {
      select(null);
      fail(message(e));
    } finally {
      loading(false);
    }
  }
  return (
    <>
      <h1>Управление платформой</h1>
      <button className="at-link" onClick={leave}>
        ← В личное пространство
      </button>
      <div className="at-tabs">
        {registry && (
          <button
            disabled={busy}
            aria-pressed={!history}
            onClick={() => void load(false)}
          >
            Реестр
          </button>
        )}
        {audit && (
          <button
            disabled={busy}
            aria-pressed={history}
            onClick={() => void load(true)}
          >
            История
          </button>
        )}
      </div>
      {notice && <p role="status">{notice}</p>}
      {error ? (
        <section className="at-box" role="alert">
          <p>{error}</p>
          <button onClick={refresh}>Обновить данные</button>
        </section>
      ) : busy ? (
        <p role="status">Обновляем данные…</p>
      ) : history ? (
        <>
          <h2>История действий</h2>
          {!events.length && <p>Действий пока нет.</p>}
          {events.map((e) => (
            <article className="at-box" key={e.seq}>
              <strong>
                {actions[e.operation]} · {e.target}
              </strong>
              <p>Кто изменил — {e.actor}</p>
              <time>{new Date(e.occurred_at).toLocaleString("ru-RU")}</time>
              <p>
                {states[e.result.status]} ·{" "}
                {e.result.rights
                  .map((r) => labels[r as keyof typeof labels])
                  .join(", ")}
              </p>
            </article>
          ))}
          {more && (
            <button onClick={() => void load(true, events.at(-1)?.seq)}>
              Показать более ранние
            </button>
          )}
        </>
      ) : edit && owner ? (
        <form
          className="at-box at-admin"
          onSubmit={(e) => {
            e.preventDefault();
            void save();
          }}
        >
          <h2>{actions[edit.op]}</h2>
          <label>
            Идентификатор пользователя
            <input
              autoFocus maxLength={128}
              required
              readOnly={!!edit.row}
              value={target}
              onChange={(e) => identify(e.target.value)}
              aria-describedby="subject-help"
            />
          </label>
          <p id="subject-help">
            {duplicate
              ? "Пользователь уже в реестре. Выберите его запись."
              : id === context.subject_id
                ? "Владелец не может назначить себя."
                : "Укажите внутренний идентификатор пользователя, который уже вошёл через Telegram. Сервер проверит привязку."}
          </p>
          {permissions && (
            <fieldset>
              <legend>Выберите хотя бы одно право</legend>
              {Object.entries(labels).map(([r, label]) => (
                <label key={r}>
                  <input
                    type="checkbox"
                    checked={rights.includes(r)}
                    onChange={(e) =>
                      choose(
                        e.target.checked
                          ? [...rights, r]
                          : rights.filter((x) => x !== r),
                      )
                    }
                  />
                  {label}
                </label>
              ))}
            </fieldset>
          )}
          <p>
            {edit.op === "revoke"
              ? "Доступ будет отозван. Для возврата потребуется новое назначение."
              : edit.op === "suspend"
                ? "Доступ будет закрыт до возобновления."
                : edit.op === "resume"
                  ? "Пользователь снова получит ранее назначенные права."
                  : "Администратор сможет только просматривать выбранные разделы."}
          </p>
          <button
            disabled={
              !id ||
              duplicate ||
              id === context.subject_id ||
              (permissions && !rights.length)
            }
          >
            Подтвердить
          </button>
          <button type="button" onClick={() => select(null)}>
            Отмена
          </button>
        </form>
      ) : (
        <>
          <h2>Администраторы</h2>
          {owner && (
            <button onClick={() => start("grant")}>
              Назначить администратора
            </button>
          )}
          {!admins.length && <p>В реестре пока нет назначений.</p>}
          {admins.map((a) => (
            <section className="at-box" key={a.subject_id}>
              <strong>{a.subject_id}</strong>
              <p>{states[a.status]}</p>
              <p>
                {a.rights
                  .map((r) => labels[r as keyof typeof labels])
                  .join(", ")}
              </p>
              {owner &&
                (a.status === "active"
                  ? ["change", "suspend", "revoke"]
                  : a.status === "suspended"
                    ? ["resume", "revoke"]
                    : ["grant"]
                ).map((op) => (
                  <button key={op} onClick={() => start(op as Operation, a)}>
                    {actions[op as Operation]}
                  </button>
                ))}
            </section>
          ))}
        </>
      )}
    </>
  );
}
