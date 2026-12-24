import { useEffect, useRef, useState } from "react";
import {
  commands,
  validName,
  validReply,
  type Target,
  type Change,
  type Revision,
} from "../api/ftCommands";
import { readResources, listBindings } from "../api/management";
import type { PersonalProject } from "../api/ftProjects";
import { useDraft } from "./sessionDraft";

type Group = { label: string; target: Target };
export function CommandGroups({ project }: { project: PersonalProject }) {
  const [groups, set] = useState<Group[]>([]);
  const [selected, pick] = useState("");
  const [revision, refresh] = useState(0);
  const [status, report] = useState("Загружаем группы…");
  const { project_id, community_id } = project;
  useEffect(() => {
    let active = true;
    report("Загружаем группы…");
    set([]);
    pick("");
    Promise.all([readResources(project_id), listBindings(project_id)])
      .then(([resources, bindings]) => {
        if (!active) return;
        const options: Group[] = [];
        for (const b of bindings.result.items) {
          if (
            b.project_id !== project_id ||
            b.binding_state !== "ACTIVE" ||
            !b.binding_id?.trim()
          )
            continue;
          const group = resources.result.items.find(
            (r) =>
              r.resource_id === b.primary_resource_id &&
              r.community_id === community_id &&
              r.resource_type === "GROUP" &&
              ["VERIFIED", "ACTIVE"].includes(r.state),
          );
          if (!group?.resource_id?.trim()) continue;
          options.push({
            label: `${group.name || group.resource_id} · ${b.bot_id}`,
            target: {
              project_id,
              binding_id: b.binding_id,
              resource_id: group.resource_id,
            },
          });
        }
        set(options);
        report(
          options.length
            ? ""
            : "Нет подтверждённых групп с активной привязкой. Проверьте настройки бота.",
        );
      })
      .catch(() => {
        if (active) report("Не удалось проверить привязки групп.");
      });
    return () => {
      active = false;
    };
  }, [project_id, community_id, revision]);
  const group = groups.find((g) => g.target.binding_id === selected);
  return (
    <>
      <section className="at-box ft-command">
        <h2>Команды группы</h2>
        {status ? (
          <p role="status">{status}</p>
        ) : (
          <label>
            Привязанная группа
            <select value={selected} onChange={(e) => pick(e.target.value)}>
              <option value="">Выберите группу</option>
              {groups.map((g) => (
                <option key={g.target.binding_id} value={g.target.binding_id}>
                  {g.label}
                </option>
              ))}
            </select>
          </label>
        )}
        <button onClick={() => refresh((x) => x + 1)}>Обновить группы</button>
      </section>
      {group && (
        <Editor key={JSON.stringify(group.target)} target={group.target} />
      )}
    </>
  );
}

type View = Awaited<ReturnType<typeof commands>>;
const actions = {
  save: "Сохранение",
  enable: "Включение",
  disable: "Отключение",
};
const date = (n: number) => new Date(n * 1000).toLocaleString("ru-RU");
function Editor({ target }: { target: Target }) {
  const [data, set] = useState<View>();
  const [busy, wait] = useState(true);
  const [error, fail] = useState("");
  const [notice, notify] = useState("");
  const [draft, write] = useDraft(`command:${JSON.stringify(target)}`);
  const {
    name,
    reply,
    version,
  }: { name: string; reply: string; version: number } = draft
    ? JSON.parse(draft)
    : { name: "", reply: "", version: 0 };
  const current = data?.commands.find((r) => r.name === name);
  const changed = (current?.version ?? 0) !== version;
  const flight = useRef<AbortController | null>(null);
  async function run(q: Change, prior?: Revision) {
    if (flight.current) return;
    const controller = new AbortController();
    flight.current = controller;
    wait(true);
    fail("");
    notify("");
    try {
      const view = await commands(target, q, prior, controller.signal);
      if (controller.signal.aborted) return;
      set(view);
      if (q.op !== "list") {
        if (q.op === "save") write("");
        notify(
          q.op === "save"
            ? "Команда сохранена."
            : q.op === "enable"
              ? "Команда включена."
              : "Команда отключена.",
        );
      }
    } catch (e) {
      if (controller.signal.aborted) return;
      set(undefined);
      const code = e instanceof Error ? e.message : "";
      fail(
        code === "409"
          ? "Версия изменилась. Сверьте черновик с текущей командой."
          : code === "403"
            ? "Нет доступа. Проверьте права владельца и привязку бота."
            : q.op === "list"
              ? "Не удалось проверить команды и историю."
              : "Результат изменения неизвестен. Обновите список перед следующей попыткой.",
      );
    } finally {
      if (flight.current === controller) {
        flight.current = null;
        wait(false);
      }
    }
  }
  useEffect(() => {
    void run({ op: "list" });
    return () => {
      flight.current?.abort();
      flight.current = null;
    };
  }, []);
  const deliveries = data?.operations.filter((e) => e.op === "reply") ?? [];
  return (
    <>
      <section className="at-box ft-command">
        <h2>Команды и ответы</h2>
        {busy && <p role="status">Проверяем данные…</p>}
        {error && <p role="alert">{error}</p>}
        {notice && <p role="status">{notice}</p>}
        <button disabled={busy} onClick={() => void run({ op: "list" })}>
          Обновить команды и историю
        </button>
        {data && !data.commands.length && (
          <p>Команд пока нет. Новую команду нужно включить после сохранения.</p>
        )}
        {data?.commands.map((r) => (
          <article key={r.name}>
            <strong>{r.name}</strong> · {r.enabled ? "Включена" : "Отключена"} ·
            v{r.version}
            <p className="ft-reply">{r.reply}</p>
            <button
              disabled={busy || !!draft}
              onClick={() =>
                write(
                  JSON.stringify({
                    name: r.name,
                    reply: r.reply,
                    version: r.version,
                  }),
                )
              }
            >
              Изменить ответ
            </button>
            <button
              disabled={busy || name === r.name}
              onClick={() =>
                void run(
                  {
                    op: r.enabled ? "disable" : "enable",
                    name: r.name,
                    expected_version: r.version,
                  },
                  r,
                )
              }
            >
              {r.enabled ? "Отключить" : "Включить"}
            </button>
          </article>
        ))}
      </section>
      {data && (
        <form
          className="at-box ft-command"
          onSubmit={(e) => {
            e.preventDefault();
            if (
              !busy &&
              !changed &&
              current?.reply !== reply &&
              validName(name) &&
              validReply(reply)
            )
              void run(
                { op: "save", name, reply, expected_version: version },
                current,
              );
          }}
        >
          <h2>{version ? "Изменить ответ" : "Новая команда"}</h2>
          <label>
            Команда
            <input
              disabled={busy}
              readOnly={!!version}
              value={name}
              placeholder="/help"
              maxLength={33}
              onChange={(e) =>
                write(JSON.stringify({ name: e.target.value, reply, version }))
              }
            />
          </label>
          <small>После / допустимы от 1 до 32 символов — a–z, цифры и _.</small>
          <label>
            Ответ бота
            <textarea
              disabled={busy}
              rows={4}
              value={reply}
              onChange={(e) =>
                write(JSON.stringify({ name, reply: e.target.value, version }))
              }
            />
          </label>
          <small>{Array.from(reply).length} / 1024</small>
          {changed &&
            (current ? (
              <>
                <p role="alert">
                  Сверьте черновик с текущим ответом версии {current.version}.
                </p>
                <p className="ft-reply">{current.reply}</p>
                <button
                  type="button"
                  disabled={busy}
                  onClick={() =>
                    write(
                      JSON.stringify({ name, reply, version: current.version }),
                    )
                  }
                >
                  Продолжить с черновиком на версии {current.version}
                </button>
              </>
            ) : (
              <p role="alert">
                Команда больше не найдена. Перед созданием новой команды
                проверьте группу и привязку.
              </p>
            ))}
          <button
            disabled={
              busy ||
              changed ||
              !validName(name) ||
              !validReply(reply) ||
              current?.reply === reply
            }
          >
            Сохранить команду
          </button>
          {draft && (
            <button type="button" disabled={busy} onClick={() => write("")}>
              Сбросить черновик
            </button>
          )}
        </form>
      )}
      {data && (
        <section className="at-box ft-command">
          <h2>Доставка ответов</h2>
          {!deliveries.length && (
            <p>
              Данных о доставке пока нет. Вызовите включённую команду в группе и
              обновите историю.
            </p>
          )}
          {deliveries.map((e) => (
            <article key={e.operation_id}>
              <strong>
                {e.name} · v{e.version}
              </strong>
              <b data-phase={e.status}>
                {e.status === "SUCCESS"
                  ? `Доставлено · сообщение №${e.message_id}`
                  : e.status === "PENDING"
                    ? "Ожидаем подтверждения"
                    : "Доставка не подтверждена"}
              </b>
              <small>{date(e.finished_at ?? e.at)}</small>
            </article>
          ))}
          <h2>История изменений</h2>
          {!data.history.length && <p>Изменений пока нет.</p>}
          {data.history
            .slice()
            .reverse()
            .map((r) => (
              <details key={r.operation_id}>
                <summary>
                  {r.name} · v{r.version} · {actions[r.op]}
                </summary>
                <p>
                  {date(r.at)} · {r.actor}
                </p>
                <p className="ft-reply">{r.reply}</p>
              </details>
            ))}
        </section>
      )}
    </>
  );
}
