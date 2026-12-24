import { useDraft } from "./sessionDraft";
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
  const [browse, showBrowse] = useState(false);
  const [history, showHistory] = useState(!registry);
  const [admins, setAdmins] = useState<Admin[]>([]);
  const [events, setEvents] = useState<Event[]>([]);
  const [busy, loading] = useState(true);
  const [error, fail] = useState("");
  const [notice, notify] = useState("");
  const [more, setMore] = useState(false);
  const [edit, select] = useState<{ op: Operation; row?: Admin } | null>(null);
  const [target, identify] = useDraft("adminTarget");
  const [saved, store] = useDraft("adminRights");
  const [rights, setRights] = useState<string[]>([]);
  function choose(next: string[]) {
    setRights(next);
    store(JSON.stringify([edit?.row?.subject_id, edit?.row?.version, next]));
  }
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
    const [subject, version, draft] = saved ? JSON.parse(saved) : [];
    setRights(
      draft &&
        subject === (row?.subject_id ?? null) &&
        version === (row?.version ?? null)
        ? draft
        : (row?.rights ?? []),
    );
    notify("");
  }
  const permissions = edit?.op === "grant" || edit?.op === "change";
  const id = edit?.row?.subject_id ?? target.trim();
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
      store("");
      if (!edit.row) identify("");
      notify("Изменения сохранены.");
    } catch (e) {
      select(null);
      fail(message(e));
    } finally {
      loading(false);
    }
  }
  if (registry && browse)
    return (
      <Browse
        audit={audit}
        back={() => {
          showBrowse(false);
          void load(false);
        }}
      />
    );
  return (
    <>
      <h1>Управление платформой</h1>
      <button className="at-link" onClick={leave}>
        ← В личное пространство
      </button>
      {registry && !edit && (
        <button
          className="at-link"
          disabled={busy}
          onClick={() => showBrowse(true)}
        >
          Проекты платформы
        </button>
      )}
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
              autoFocus
              maxLength={128}
              required
              readOnly={!!edit.row}
              value={edit.row?.subject_id ?? target}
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
          <button
            type="button"
            onClick={() => {
              store("");
              if (!edit.row) identify("");
              select(null);
            }}
          >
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

type Item = {
  project_id: string;
  name?: string;
  status?: string;
  state?: string;
  resource_id?: string;
  resource_type?: string;
  command_id?: string;
  event_id?: string;
  created_at: number;
};
type Page = {
  items: Item[];
  total: number;
  offset: number;
  limit: number;
  next_offset: number | null;
};
type BrowseMode = "projects" | "resources" | "timeline";
function Browse({ audit, back }: { audit: boolean; back: () => void }) {
  const [project, setProject] = useState<Item | null>(null);
  const [mode, setMode] = useState<BrowseMode>("projects");
  const [page, setPage] = useState<Page | null>(null);
  const [query, setQuery] = useState("");
  const [search, setSearch] = useDraft("search");
  const [error, fail] = useState("");
  const [busy, wait] = useState(true);
  async function load(
    operation: BrowseMode,
    row: Item | null,
    q = "",
    offset = 0,
  ) {
    if (operation === "timeline" && !audit) return;
    setMode(operation);
    setProject(row);
    setQuery(q);
    wait(true);
    fail("");
    setPage(null);
    try {
      const data = await request<Page>(operation, {
        ...(row ? { project_id: row.project_id } : {}),
        ...(q ? { q } : {}),
        offset,
        limit: 25,
      });
      if (
        !Array.isArray(data.items) ||
        data.offset !== offset ||
        data.limit !== 25 ||
        data.items.length > 25 ||
        !Number.isSafeInteger(data.total) ||
        data.total < 0 ||
        (data.next_offset !== null && data.next_offset !== offset + 25) ||
        !data.items.every(
          (i) =>
            typeof i.project_id === "string" &&
            (!row || row.project_id === i.project_id) &&
            Number.isSafeInteger(i.created_at) &&
            (operation === "timeline"
              ? typeof i.command_id === "string" &&
                typeof i.event_id === "string"
              : typeof i.name === "string") &&
            (operation === "resources"
              ? typeof i.resource_id === "string" &&
                typeof i.resource_type === "string"
              : true) &&
            typeof (i.status ?? i.state) === "string",
        )
      )
        throw Error();
      setPage(data);
    } catch (e) {
      fail(message(e));
    } finally {
      wait(false);
    }
  }
  useEffect(() => {
    void load("projects", null);
  }, []);
  const captions: Record<string, string> = {
    ACTIVE: "Активен",
    STAGED: "Подготовка",
    VERIFIED: "Подтверждено",
    DISABLED: "Отключён",
    FAILED: "Ошибка",
    PENDING: "В ожидании",
    COMPLETED: "Завершено",
  };
  return (
    <>
      <button
        className="at-link"
        onClick={() => (project ? void load("projects", null) : back())}
        disabled={busy}
      >
        ← {project ? "Все проекты" : "Управление платформой"}
      </button>
      <h1>{project?.name ?? "Проекты платформы"}</h1>
      {project && (
        <div className="at-tabs">
          <button
            disabled={busy}
            aria-pressed={mode === "resources"}
            onClick={() => void load("resources", project)}
          >
            Ресурсы
          </button>
          {audit && (
            <button
              disabled={busy}
              aria-pressed={mode === "timeline"}
              onClick={() => void load("timeline", project)}
            >
              Журнал
            </button>
          )}
        </div>
      )}
      <form
        className="at-box"
        key={mode}
        onSubmit={(e) => {
          e.preventDefault();
          if (!busy)
            void load(
              mode,
              project,
              String(new FormData(e.currentTarget).get("q") ?? "").trim(),
            );
        }}
      >
        <label>
          Поиск по названию, коду или статусу
          <input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            name="q"
            type="search"
            maxLength={128}
          />
        </label>
        <button disabled={busy}>Найти</button>
      </form>
      {busy && <p role="status">Загружаем…</p>}
      {error && (
        <section className="at-box" role="alert">
          <p>{error}</p>
          <button onClick={() => void load(mode, project, query)}>
            Обновить
          </button>
        </section>
      )}
      {page && (
        <>
          <p role="status">
            {page.total ? "Найдено записей — " + page.total : "Записей нет"}
          </p>
          {page.items.map((i) => (
            <article
              className="at-box"
              key={i.event_id ?? i.resource_id ?? i.project_id}
            >
              <strong>{i.name ?? i.command_id}</strong>
              <p>{captions[i.status ?? i.state!] ?? i.status ?? i.state}</p>
              <time>
                {new Date(i.created_at * 1000).toLocaleString("ru-RU")}
              </time>
              {mode === "projects" && (
                <button onClick={() => void load("resources", i)}>
                  Открыть проект
                </button>
              )}
            </article>
          ))}
          {page.offset > 0 && (
            <button
              onClick={() =>
                void load(mode, project, query, Math.max(0, page.offset - 25))
              }
            >
              Предыдущая страница
            </button>
          )}
          {page.next_offset !== null && (
            <button
              onClick={() => void load(mode, project, query, page.next_offset!)}
            >
              Следующая страница
            </button>
          )}
        </>
      )}
    </>
  );
}
