import { useDraft } from "./sessionDraft";
import { useEffect, useRef, useState } from "react";
import { callContract, newRequestId } from "../api/client";
import { useSession } from "../state/sessionContext";

const labels = {
  "registry.read": "Просмотр реестра",
  "audit.read": "Просмотр истории",
};
const hints = {
  "registry.read":
    "Открывает обзор, пользователей, администраторов, проекты и ресурсы. Без изменения прав.",
  "audit.read":
    "Открывает историю назначений. Для журнала проекта нужен также просмотр реестра.",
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
  previous?: Admin | null;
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
    context.rights.includes("registry.read") &&
    context.global_owner &&
    session.sessionOwner &&
    context.rights.includes("registry.manage");
  const registry = context.rights.includes("registry.read");
  const audit = context.rights.includes("audit.read");
  const [overview, showOverview] = useState(false);
  const [directory, showDirectory] = useState(false);
  const writing = useRef(false);
  const [browse, showBrowse] = useState(false);
  const [history, showHistory] = useState(!registry);
  const [admins, setAdmins] = useState<Admin[]>([]);
  const [events, setEvents] = useState<Event[]>([]);
  const [older, loadingOlder] = useState(false);
  const [olderError, failOlder] = useState("");
  const paging = useRef(false);
  const [busy, loading] = useState(true);
  const [error, fail] = useState("");
  const [notice, notify] = useState("");
  const [more, setMore] = useState(false);
  const [edit, select] = useState<{
    op: Operation;
    row?: Admin;
    candidate?: VerifiedUser;
  } | null>(null);
  const [target, identify] = useDraft("adminTarget");
  const [saved, store] = useDraft("adminRights");
  const [rights, setRights] = useState<string[]>([]);
  function choose(next: string[]) {
    setRights(next);
    store(
      JSON.stringify([
        edit?.row?.subject_id ?? edit?.candidate?.subject_id,
        edit?.row?.version ?? edit?.candidate?.version,
        next,
      ]),
    );
  }
  async function load(log: boolean, before?: number) {
    if (paging.current || (log ? !audit : !registry)) return;
    paging.current = true;
    if (before) loadingOlder(true);
    else loading(true);
    failOlder("");
    fail("");
    notify("");
    select(null);
    showHistory(log);
    try {
      if (log && audit) {
        const rows = await request<Event[]>("audit", before ? { before } : {});
        if (
          !Array.isArray(rows) ||
          rows.length > 100 ||
          !rows.every(
            (e, index) =>
              Number.isSafeInteger(e.seq) &&
              e.seq > 0 &&
              e.seq < (index ? rows[index - 1].seq : (before ?? Infinity)) &&
              typeof e.target === "string" &&
              typeof e.actor === "string" &&
              Object.hasOwn(actions, e.operation) &&
              Number.isFinite(Date.parse(e.occurred_at)) &&
              validAdmin(e.result) &&
              e.result.subject_id === e.target &&
              (e.previous == null ||
                (validAdmin(e.previous) &&
                  e.previous.subject_id === e.target &&
                  e.previous.version + 1 === e.result.version)),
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
      if (before) failOlder(message(e));
      else fail(message(e));
    } finally {
      paging.current = false;
      loadingOlder(false);
      loading(false);
    }
  }
  useEffect(() => {
    void load(!registry);
  }, []);
  function start(op: Operation, row?: Admin, candidate?: VerifiedUser) {
    if (
      !owner ||
      busy ||
      writing.current ||
      (candidate && (op !== "grant" || !eligible(candidate)))
    )
      return;
    showDirectory(false);
    select({ op, row, candidate });
    const [subject, version, draft] = saved ? JSON.parse(saved) : [];
    setRights(
      draft &&
        subject === (row?.subject_id ?? candidate?.subject_id ?? null) &&
        version === (row?.version ?? candidate?.version ?? null)
        ? draft
        : (row?.rights ?? []),
    );
    notify("");
  }
  const permissions = edit?.op === "grant" || edit?.op === "change";
  function eligible(user: VerifiedUser) {
    if (user.global_owner || user.subject_id === context.subject_id)
      return false;
    const prior = admins.find((a) => a.subject_id === user.subject_id);
    return user.admin_status === null
      ? !prior
      : user.admin_status === "revoked" &&
          prior?.status === "revoked" &&
          prior.version === user.version;
  }
  const id =
    edit?.row?.subject_id ?? edit?.candidate?.subject_id ?? target.trim();
  const duplicate = edit?.candidate
    ? !eligible(edit.candidate)
    : !edit?.row && admins.some((a) => a.subject_id === id);
  async function save() {
    if (
      !owner ||
      writing.current ||
      !edit ||
      busy ||
      !id ||
      duplicate ||
      id === context.subject_id ||
      (permissions && !rights.length)
    )
      return;
    writing.current = true;
    loading(true);
    try {
      const version = edit.row?.version ?? edit.candidate?.version ?? 0;
      const updated = await request<Admin>(edit.op, {
        target_id: id,
        expected_version: version,
        ...(permissions ? { rights } : {}),
      });
      if (
        !validAdmin(updated) ||
        updated.subject_id !== id ||
        updated.version !== version + 1 ||
        updated.status !==
          (edit.op === "revoke"
            ? "revoked"
            : edit.op === "suspend"
              ? "suspended"
              : "active") ||
        (permissions &&
          (updated.rights.length !== rights.length ||
            !rights.every((r) => updated.rights.includes(r))))
      )
        throw Error();
      setAdmins((old) => [updated, ...old.filter((a) => a.subject_id !== id)]);
      select(null);
      store("");
      if (!edit.row && !edit.candidate) identify("");
      notify("Изменения сохранены.");
    } catch (e) {
      select(null);
      fail(message(e));
    } finally {
      writing.current = false;
      loading(false);
    }
  }
  if (registry && directory)
    return (
      <Directory
        audit={audit}
        back={() => {
          showDirectory(false);
          void load(false);
        }}
        canGrant={(u) => owner && eligible(u)}
        grant={(u) => start("grant", undefined, u)}
      />
    );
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
      <h1>{registry ? "Управление платформой" : "Аудит платформы"}</h1>
      <button className="at-link" onClick={leave}>
        ← В личное пространство
      </button>

      {registry && !edit && (
        <>
          <button
            className="at-link"
            aria-expanded={overview}
            onClick={() => showOverview((v) => !v)}
          >
            Обзор платформы{" "}
            <span aria-hidden="true">{overview ? "−" : "+"}</span>
          </button>
          {overview && <Overview />}
          <button
            className="at-link"
            disabled={busy || older || !!error}
            onClick={() => {
              notify("");
              showDirectory(true);
            }}
          >
            Пользователи платформы
          </button>
          <button
            className="at-link"
            disabled={busy || older}
            onClick={() => showBrowse(true)}
          >
            Проекты платформы
          </button>
        </>
      )}
      <div className="at-tabs">
        {registry && (
          <button
            disabled={busy || older}
            aria-pressed={!history}
            onClick={() => void load(false)}
          >
            Реестр
          </button>
        )}
        {audit && (
          <button
            disabled={busy || older}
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
      ) : history && audit ? (
        <AuditHistory
          events={events}
          registry={registry}
          admins={admins}
          more={more}
          busy={older}
          error={olderError}
          loadMore={() => void load(true, events.at(-1)?.seq)}
        />
      ) : !registry ? null : edit && owner ? (
        <form
          className="at-box at-admin"
          onSubmit={(e) => {
            e.preventDefault();
            void save();
          }}
        >
          <h2>{actions[edit.op]}</h2>
          {edit.candidate ? (
            <p>
              Назначить администратором подтверждённого пользователя{" "}
              <strong>{edit.candidate.subject_id}</strong>?
            </p>
          ) : (
            <>
              {!edit.row && (
                <button
                  type="button"
                  onClick={() => {
                    select(null);
                    showDirectory(true);
                  }}
                >
                  Выбрать из подтверждённых пользователей
                </button>
              )}
              <label>
                Идентификатор пользователя
                <input
                  autoFocus={!!edit.row}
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
            </>
          )}
          {permissions && (
            <fieldset>
              <legend>Выберите хотя бы одно право</legend>
              {Object.entries(labels).map(([r, label]) => (
                <div key={r}>
                  <label>
                    <input
                      type="checkbox"
                      aria-describedby={`hint-${r}`}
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
                  <small id={`hint-${r}`}>
                    {hints[r as keyof typeof hints]}
                  </small>
                </div>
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
              if (!edit.row && !edit.candidate) identify("");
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
                a.subject_id !== context.subject_id &&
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
  created_at: number | null;
  activated_at?: number | null;
  owner_subject_id?: string | null;
};
type Page<T = Item> = {
  items: T[];
  total: number;
  offset: number;
  limit: number;
  next_offset: number | null;
};
type BrowseMode = "projects" | "resources" | "timeline";
function timestamp(value: unknown): value is number {
  return (
    typeof value === "number" &&
    Number.isSafeInteger(value) &&
    value > 0 &&
    value <= 8640000000000
  );
}
function DateLabel({ seconds }: { seconds: number }) {
  const date = new Date(seconds * 1000);
  return (
    <time dateTime={date.toISOString()}>{date.toLocaleString("ru-RU")}</time>
  );
}
function Browse({
  audit,
  back,
  owner,
}: {
  audit: boolean;
  back: () => void;
  owner?: string;
}) {
  const [project, setProject] = useState<Item | null>(null);
  const [mode, setMode] = useState<BrowseMode>("projects");
  const [page, setPage] = useState<Page | null>(null);
  const [query, setQuery] = useState("");
  const [draft, saveDraft] = useDraft("search");
  const [search, setSearch] = useState(owner ? "" : draft);
  const positions = useRef(
    new Map<BrowseMode, { q: string; offset: number; search: string }>(),
  );
  const latest = useRef(0);
  function navigate(next: BrowseMode, row: Item | null) {
    if (next === mode) return;
    positions.current.set(mode, {
      q: query,
      offset: page?.offset ?? 0,
      search,
    });
    if (mode === "projects") {
      positions.current.delete("resources");
      positions.current.delete("timeline");
    }
    const prior = positions.current.get(next);
    setSearch(prior?.search ?? "");
    void load(next, row, prior?.q, prior?.offset);
  }
  const [error, fail] = useState("");
  const [busy, wait] = useState(true);
  async function load(
    operation: BrowseMode,
    row: Item | null,
    q = "",
    offset = 0,
  ) {
    if (operation === "timeline" && !audit) return;
    if (owner && row && row.owner_subject_id !== owner) return;
    const requestNumber = ++latest.current;
    setMode(operation);
    setProject(row);
    setQuery(q);
    wait(true);
    fail("");
    setPage(null);
    try {
      const data = await request<Page>(operation, {
        ...(row ? { project_id: row.project_id } : {}),
        ...(operation === "projects" && owner
          ? { owner_subject_id: owner }
          : {}),
        ...(q ? { q } : {}),
        offset,
        limit: 25,
      });
      if (
        !Array.isArray(data.items) ||
        data.offset !== offset ||
        data.limit !== 25 ||
        data.items.length > 25 ||
        (operation === "projects" &&
          owner &&
          data.items.some((i) => i.owner_subject_id !== owner)) ||
        !Number.isSafeInteger(data.total) ||
        data.total < 0 ||
        (data.next_offset !== null && data.next_offset !== offset + 25) ||
        !data.items.every(
          (i) =>
            typeof i.project_id === "string" &&
            (!row || row.project_id === i.project_id) &&
            i.project_id.trim() !== "" &&
            (timestamp(i.created_at) ||
              (operation === "projects" &&
                i.status === "STAGED" &&
                i.created_at === null)) &&
            (operation !== "projects" ||
              i.activated_at == null ||
              timestamp(i.activated_at)) &&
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
      if (latest.current === requestNumber) setPage(data);
    } catch (e) {
      if (latest.current === requestNumber)
        fail(
          owner &&
            operation === "projects" &&
            !(e as { httpStatus?: number })?.httpStatus
            ? "Не удалось проверить принадлежность проектов."
            : message(e),
        );
    } finally {
      if (latest.current === requestNumber) wait(false);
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
        onClick={() => (project ? navigate("projects", null) : back())}
        disabled={busy}
      >
        ←{" "}
        {project
          ? owner
            ? "Проекты пользователя"
            : "Все проекты"
          : owner
            ? "К карточке пользователя"
            : "Управление платформой"}
      </button>
      <h1>
        {project?.name ??
          (owner ? "Проекты пользователя" : "Проекты платформы")}
      </h1>
      {owner && <p>Владелец — {owner}</p>}
      {project && (
        <div className="at-tabs">
          <button
            disabled={busy}
            aria-pressed={mode === "resources"}
            onClick={() => navigate("resources", project)}
          >
            Ресурсы
          </button>
          {audit && (
            <button
              disabled={busy}
              aria-pressed={mode === "timeline"}
              onClick={() => navigate("timeline", project)}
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
            onChange={(e) => {
              setSearch(e.target.value);
              if (!owner && mode === "projects") saveDraft(e.target.value);
            }}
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
              {i.created_at !== null ? (
                <p>
                  {mode === "projects" ? "Создан — " : ""}
                  <DateLabel seconds={i.created_at} />
                </p>
              ) : (
                <p>Дата создания не указана</p>
              )}
              {mode === "projects" && i.activated_at != null && (
                <p>
                  Активирован — <DateLabel seconds={i.activated_at} />
                </p>
              )}
              {mode === "projects" && (
                <button onClick={() => navigate("resources", i)}>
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

const metrics = {
  verified_users: "Подтверждённые пользователи",
  active_admins: "Активные администраторы",
  suspended_admins: "Приостановленные назначения",
  revoked_admins: "Отозванные назначения",
  active_projects: "Активные проекты",
  staged_projects: "Черновики проектов",
  resources: "Ресурсы",
  operations: "Операции",
};
type Counts = Record<keyof typeof metrics, number>;
const countKeys = Object.keys(metrics) as (keyof Counts)[];
function Overview() {
  const [revision, bump] = useState(0);
  const [snapshot, set] = useState<{ counts: Counts; received: Date }>();
  const [error, fail] = useState("");
  useEffect(() => {
    let current = true;
    request<Counts>("overview")
      .then((counts) => {
        if (
          !countKeys.every(
            (k) => Number.isSafeInteger(counts[k]) && counts[k] >= 0,
          )
        )
          throw Error();
        if (current) set({ counts, received: new Date() });
      })
      .catch(() => {
        if (current) fail("Не удалось загрузить обзор.");
      });
    return () => {
      current = false;
    };
  }, [revision]);
  return (
    <section className="at-box" aria-label="Обзор платформы">
      {snapshot ? (
        <>
          <small>
            Данные получены{" "}
            <time dateTime={snapshot.received.toISOString()}>
              {snapshot.received.toLocaleString("ru-RU")}
            </time>
          </small>
          <dl
            style={{
              display: "grid",
              gridTemplateColumns: "minmax(0,1fr) auto",
              gap: "8px 12px",
              margin: 0,
            }}
          >
            {countKeys.map((k) => (
              <div style={{ display: "contents" }} key={k}>
                <dt>{metrics[k]}</dt>
                <dd
                  style={{
                    margin: 0,
                    textAlign: "right",
                    fontWeight: 700,
                    fontVariantNumeric: "tabular-nums",
                  }}
                >
                  {snapshot.counts[k].toLocaleString("ru-RU")}
                </dd>
              </div>
            ))}
          </dl>
        </>
      ) : error ? (
        <p role="alert">{error}</p>
      ) : (
        <p role="status">Загружаем обзор…</p>
      )}
      <button
        disabled={!snapshot && !error}
        onClick={() => {
          set(undefined);
          fail("");
          bump((n) => n + 1);
        }}
      >
        Обновить обзор
      </button>
    </section>
  );
}

type VerifiedUser = {
  registered_at?: number;
  owned_projects?: number;
  subject_id: string;
  global_owner: boolean;
  admin_status: Admin["status"] | null;
  version: number;
};
function hasProfile(
  u: VerifiedUser,
): u is VerifiedUser & { registered_at: number; owned_projects: number } {
  return (
    timestamp(u.registered_at) &&
    typeof u.owned_projects === "number" &&
    Number.isSafeInteger(u.owned_projects) &&
    u.owned_projects >= 0
  );
}
function validUser(u: VerifiedUser) {
  return (
    u &&
    typeof u.subject_id === "string" &&
    u.subject_id.trim() !== "" &&
    typeof u.global_owner === "boolean" &&
    Number.isSafeInteger(u.version) &&
    (u.admin_status === null
      ? u.version === 0
      : typeof u.admin_status === "string" &&
        Object.hasOwn(states, u.admin_status) &&
        u.version > 0)
  );
}
const pageSize = 10;
function Directory({
  audit,
  back,
  canGrant,
  grant,
}: {
  back: () => void;
  audit: boolean;
  canGrant: (user: VerifiedUser) => boolean;
  grant: (user: VerifiedUser) => void;
}) {
  const [search, setSearch] = useState("");
  const [query, load] = useState({ q: "", offset: 0 });
  const [page, set] = useState<Page<VerifiedUser>>();
  const [error, fail] = useState("");
  const [selected, open] = useState<VerifiedUser>();
  const [projects, showProjects] = useState(false);
  const [roleFilter, filterRole] = useState("");
  const [sort, sortBy] = useState("server");
  const { q, offset } = query;
  function go(q: string, offset = 0) {
    set(undefined);
    fail("");
    open(undefined);
    setSearch(q);
    load({ q, offset });
  }
  useEffect(() => {
    let current = true;
    const status = Object.entries(states).find(
      ([, label]) => label.toLowerCase() === q.toLowerCase(),
    )?.[0];
    request<Page<VerifiedUser>>("users", {
      ...(q ? { q: status ?? q } : {}),
      offset,
      limit: pageSize,
    })
      .then((data) => {
        if (
          !Array.isArray(data.items) ||
          data.offset !== offset ||
          data.limit !== pageSize ||
          !Number.isSafeInteger(data.total) ||
          data.total < 0 ||
          data.items.length !==
            Math.min(pageSize, Math.max(0, data.total - offset)) ||
          data.next_offset !==
            (offset + pageSize < data.total ? offset + pageSize : null) ||
          !data.items.every(validUser) ||
          new Set(data.items.map((u) => u.subject_id)).size !==
            data.items.length
        )
          throw Error();
        if (current) set(data);
      })
      .catch((e) => {
        if (current) fail(message(e));
      });
    return () => {
      current = false;
    };
  }, [query]);
  const busy = !page && !error;
  function role(u: VerifiedUser) {
    return u.global_owner
      ? "Владелец платформы"
      : u.admin_status === "active" || u.admin_status === "suspended"
        ? "Администратор"
        : "Пользователь";
  }
  if (selected && projects && hasProfile(selected))
    return (
      <Browse
        owner={selected.subject_id}
        audit={audit}
        back={() => showProjects(false)}
      />
    );
  const extended = !!page?.items.length && page.items.every(hasProfile);
  const visible = (page?.items ?? []).filter(
    (u) => !roleFilter || role(u) === roleFilter,
  );
  if (sort === "id")
    visible.sort((a, b) =>
      a.subject_id.localeCompare(b.subject_id, "ru", { numeric: true }),
    );
  if (extended && (sort === "new" || sort === "projects")) {
    const key = sort === "new" ? "registered_at" : "owned_projects";
    visible.sort((a, b) => b[key]! - a[key]!);
  }
  return (
    <>
      <button
        className="at-link"
        onClick={selected ? () => open(undefined) : back}
      >
        ← {selected ? "К списку пользователей" : "Управление платформой"}
      </button>
      {selected ? (
        <section className="at-box">
          <h1>Карточка пользователя</h1>
          <strong>{selected.subject_id}</strong>
          <p>Вход через Telegram подтверждён</p>
          <p>Роль — {role(selected)}</p>
          {!selected.global_owner && (
            <p>
              Доступ администратора —{" "}
              {selected.admin_status
                ? states[selected.admin_status]
                : "не назначен"}
            </p>
          )}
          {hasProfile(selected) && (
            <>
              <p>
                Регистрация — <DateLabel seconds={selected.registered_at} />
              </p>
              <p>Проектов во владении — {selected.owned_projects}</p>
              <button onClick={() => showProjects(true)}>
                Проекты пользователя
              </button>
            </>
          )}
          {canGrant(selected) && (
            <button onClick={() => grant(selected)}>
              Назначить администратором
            </button>
          )}
        </section>
      ) : (
        <>
          <h1>Подтверждённые пользователи</h1>
          <form
            className="at-box"
            onSubmit={(e) => {
              e.preventDefault();
              if (!busy) go(search.trim());
            }}
          >
            <label>
              Поиск по идентификатору или статусу
              <input
                className="at-user-search"
                placeholder="Действует, приостановлен, отозван"
                type="search"
                maxLength={128}
                disabled={busy}
                value={search}
                onChange={(e) => setSearch(e.target.value)}
              />
            </label>
            <button disabled={busy}>Найти</button>
            {q && (
              <button type="button" disabled={busy} onClick={() => go("")}>
                Сбросить поиск
              </button>
            )}
          </form>
          {busy && <p role="status">Загружаем пользователей…</p>}
          {error && (
            <section className="at-box" role="alert">
              <p>{error}</p>
              <button onClick={() => go(q)}>Повторить</button>
            </section>
          )}
          {page && (
            <>
              <p role="status">
                {page.items.length
                  ? `Показаны ${offset + 1}–${offset + page.items.length} из ${page.total}`
                  : offset
                    ? "Список изменился. Вернитесь на первую страницу."
                    : q
                      ? "По запросу ничего не найдено."
                      : "Подтверждённых пользователей пока нет."}
              </p>
              {page.items.length > 0 && (
                <section className="at-box ft-command">
                  <p>
                    Фильтр и сортировка действуют только на текущей странице.
                    Видно {visible.length} из {page.items.length}.
                  </p>
                  <label>
                    Роль
                    <select
                      value={roleFilter}
                      onChange={(e) => filterRole(e.target.value)}
                    >
                      <option value="">Все роли</option>
                      {[
                        "Владелец платформы",
                        "Администратор",
                        "Пользователь",
                      ].map((r) => (
                        <option key={r}>{r}</option>
                      ))}
                    </select>
                  </label>
                  <label>
                    Сортировка
                    <select
                      value={extended || sort === "id" ? sort : "server"}
                      onChange={(e) => sortBy(e.target.value)}
                    >
                      <option value="server">Порядок сервера</option>
                      <option value="id">По идентификатору</option>
                      {extended && (
                        <>
                          <option value="new">Сначала новые</option>
                          <option value="projects">Больше проектов</option>
                        </>
                      )}
                    </select>
                  </label>
                  {!visible.length && (
                    <p>На этой странице нет пользователей выбранной роли.</p>
                  )}
                </section>
              )}
              {visible.map((u) => (
                <button
                  className="at-link"
                  key={u.subject_id}
                  onClick={() => open(u)}
                >
                  <span className="ft-project-name">
                    {u.subject_id}
                    <small>
                      {role(u)}
                      {u.admin_status && ` · ${states[u.admin_status]}`}
                      {hasProfile(u) && ` · Проектов: ${u.owned_projects}`}
                    </small>
                  </span>
                  <span aria-hidden="true">›</span>
                </button>
              ))}
              {offset > 0 && (
                <button
                  onClick={() =>
                    go(q, page.items.length ? offset - pageSize : 0)
                  }
                >
                  {page.items.length
                    ? "Предыдущая страница"
                    : "Первая страница"}
                </button>
              )}
              {page.next_offset !== null && (
                <button onClick={() => go(q, page.next_offset!)}>
                  Следующая страница
                </button>
              )}
              <button onClick={() => go(q)}>Обновить список</button>
            </>
          )}
        </>
      )}
    </>
  );
}

const eventTitles: Record<Operation, string> = {
  grant: "Администратор назначен",
  change: "Права изменены",
  suspend: "Доступ приостановлен",
  resume: "Доступ возобновлён",
  revoke: "Доступ отозван",
};
function accessSummary(row: Admin) {
  if (row.status !== "active") return states[row.status];
  return (
    "Действует · " +
    row.rights.map((r) => labels[r as keyof typeof labels]).join(", ")
  );
}

function AuditHistory({
  events,
  registry,
  admins,
  more,
  busy,
  error,
  loadMore,
}: {
  events: Event[];
  registry: boolean;
  admins: Admin[];
  more: boolean;
  busy: boolean;
  error: string;
  loadMore: () => void;
}) {
  const [search, setSearch] = useState("");
  const [operation, filter] = useState("");
  const [target, open] = useState("");
  // Retain version floors across card visits, never a cached permission snapshot.
  const versions = useRef(new Map<string, number>());
  const needle = search.trim().toLowerCase();
  const visible = events.filter(
    (e) =>
      (!operation || e.operation === operation) &&
      (!needle ||
        e.actor.toLowerCase().includes(needle) ||
        e.target.toLowerCase().includes(needle)),
  );
  if (registry && target) {
    const known = admins.find((a) => a.subject_id === target)?.version ?? 0;
    const minimum = events.reduce(
      (v, e) => (e.target === target ? Math.max(v, e.result.version) : v),
      known,
    );
    return (
      <CurrentAdmin
        subject={target}
        versions={versions.current}
        minimum={minimum}
        back={() => open("")}
      />
    );
  }
  return (
    <>
      <h2>История действий</h2>
      {!events.length ? (
        <p>Действий пока нет.</p>
      ) : (
        <section className="at-box ft-command">
          <label>
            Автор или получатель
            <input
              type="search"
              maxLength={128}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Часть идентификатора"
            />
          </label>
          <label>
            Тип действия
            <select value={operation} onChange={(e) => filter(e.target.value)}>
              <option value="">Все действия</option>
              {Object.entries(eventTitles).map(([op, title]) => (
                <option key={op} value={op}>
                  {title}
                </option>
              ))}
            </select>
          </label>
          <small role="status">
            Среди загруженных записей найдено {visible.length} из{" "}
            {events.length}.
          </small>
          {(search || operation) && (
            <button
              onClick={() => {
                setSearch("");
                filter("");
              }}
            >
              Сбросить фильтры
            </button>
          )}
        </section>
      )}
      {visible.map((e) => (
        <article className="at-box" key={e.seq}>
          <strong>{eventTitles[e.operation]}</strong>
          <time dateTime={e.occurred_at}>
            {new Date(e.occurred_at).toLocaleString("ru-RU")}
          </time>
          <p>Автор — {e.actor}</p>
          <p>Получатель — {e.target}</p>
          {e.previous && <p>До изменения — {accessSummary(e.previous)}</p>}
          <p>После изменения — {accessSummary(e.result)}</p>
          {registry && (
            <button disabled={busy} onClick={() => open(e.target)}>
              Текущая карточка администратора
            </button>
          )}
        </article>
      ))}
      {error && <p role="alert">{error}</p>}
      {more && (
        <button disabled={busy} onClick={loadMore}>
          {busy ? "Загружаем…" : "Показать более ранние"}
        </button>
      )}
    </>
  );
}

function CurrentAdmin({
  subject,
  minimum,
  versions,
  back,
}: {
  subject: string;
  minimum: number;
  versions: Map<string, number>;
  back: () => void;
}) {
  const [revision, reload] = useState(0);
  const [row, set] = useState<Admin | null>();
  const [error, fail] = useState("");
  useEffect(() => {
    let current = true;
    request<{ admins: Admin[] }>("list")
      .then((result) => {
        if (!Array.isArray(result.admins) || !result.admins.every(validAdmin))
          throw Error();
        if (!current) return;
        const matches = result.admins.filter((a) => a.subject_id === subject);
        if (
          matches.length > 1 ||
          (matches.length &&
            matches[0].version < Math.max(minimum, versions.get(subject) ?? 0))
        )
          throw Error();
        if (matches[0]) versions.set(subject, matches[0].version);
        set(matches[0] ?? null);
      })
      .catch(() => {
        if (current)
          fail("Не удалось подтвердить текущие права. Обновите карточку.");
      });
    return () => {
      current = false;
    };
  }, [revision, subject, minimum, versions]);
  return (
    <>
      <button className="at-link" onClick={back}>
        ← К истории действий
      </button>
      <section className="at-box">
        <h2>Текущая карточка администратора</h2>
        <strong>{subject}</strong>
        {error ? (
          <p role="alert">{error}</p>
        ) : row === undefined ? (
          <p role="status">Проверяем реестр…</p>
        ) : row === null ? (
          <p>Записи в реестре больше нет.</p>
        ) : (
          <p>Текущий доступ — {accessSummary(row)}</p>
        )}
        <button
          disabled={row === undefined && !error}
          onClick={() => {
            set(undefined);
            fail("");
            reload((n) => n + 1);
          }}
        >
          Обновить карточку
        </button>
      </section>
    </>
  );
}
