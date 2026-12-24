import { CommandGroups } from "./CommandGroups";
import { useDraft } from "./sessionDraft";
import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { newIdempotencyKey } from "../api/client";
import {
  personalProjects,
  steps,
  type Command,
  type Step,
  type Workspace,
} from "../api/ftProjects";
import { ProjectConnection } from "./ProjectConnection";

const instructions = {
  project:
    "Проверьте название проекта. Дальше подключите свою группу Telegram.",
  resource:
    "Зарегистрируйте группу, затем подключите бота и подтвердите его права администратора. Сохранение шага не подтверждает права.",
  bot: "Добавьте бота в выбранный чат с нужными правами. Передайте токен только в защищённой форме подключения. Проверьте привязку к ресурсу.",
  commands:
    "Для команд нужен активный проект и привязанный бот с правами администратора группы. Проверяйте ответы в самом чате.",
};
const status = {
  ACTIVE: "Активен",
  STAGED: "Черновик",
  DISABLED: "Отключён",
};
function explain(e: unknown, write: boolean) {
  switch (e instanceof Error ? e.message : "") {
    case "401":
      return "Срок входа истёк. Откройте приложение снова.";
    case "403":
      return "Нет доступа к этому проекту. Обновите список доступных проектов.";
    case "409":
      return "Проекты изменились в другом окне. Обновите список перед продолжением.";
    case "400":
      return "Проверьте название и выбранный проект.";
    default:
      return write
        ? "Не удалось подтвердить изменение. Проверьте список перед повторной попыткой."
        : "Не удалось загрузить проекты. Попробуйте ещё раз.";
  }
}
export type ProjectEntry = {
  kind: "projects" | "create";
  workspace: Workspace;
  details: boolean;
};

export function PersonalProjects({
  home,
  initial,
  create,
  open,
  list,
  shared,
}: {
  home?: (next: ProjectEntry) => void;
  initial?: ProjectEntry | null;
  create: boolean;
  open: () => void;
  list: () => void;
  shared: ReactNode;
}) {
  const [data, set] = useState<Workspace | null>(initial?.workspace ?? null);
  const [busy, wait] = useState(!initial),
    [error, fail] = useState(""),
    [name, rename] = useDraft("projectName");
  const [details, show] = useState(initial?.details ?? false);
  const [opened, setOpened] = useState<string | null>(null);
  const [activating, setActivating] = useState(false);
  const inFlight = useRef<AbortController | null>(null);
  async function run(cmd: Command) {
    if (inFlight.current) return;
    const controller = new AbortController();
    inFlight.current = controller;
    wait(true);
    fail("");
    setActivating(cmd.op === "activate");
    if (cmd.op !== "save") setOpened(null);
    try {
      const next = await personalProjects(cmd, controller.signal);
      if (controller.signal.aborted) return;
      if (cmd.op === "switch" && home) {
        const before = data?.projects.find(
          (p) => p.project_id === cmd.project_id,
        );
        const after = next.projects.find(
          (p) => p.project_id === cmd.project_id,
        );
        if (
          !before ||
          !after ||
          after.state === "DISABLED" ||
          after.community_id !== before.community_id ||
          next.version !== cmd.expected_version + 1
        )
          throw Error();
        home({ kind: "projects", workspace: next, details: true });
        return;
      }
      if (cmd.op === "activate") {
        const active = next.projects.find(
          (p) => p.project_id === cmd.project_id,
        );
        // A first activation advances the workspace once. Reopening only creates a project session.
        if (
          !active ||
          !selected ||
          active.community_id !== selected.community_id ||
          next.version !==
            cmd.expected_version + (selected.state === "STAGED" ? 1 : 0)
        )
          throw Error();
        setOpened(active.project_id);
      }
      set(next);
      if (cmd.op === "create") {
        rename("");
        list();
      }
      if (cmd.op === "switch") show(true);
      if (cmd.op === "list") show(false);
    } catch (e) {
      if (!controller.signal.aborted) {
        set(null);
        show(false);
        fail(explain(e, cmd.op !== "list"));
      }
    } finally {
      if (inFlight.current === controller) {
        inFlight.current = null;
        setActivating(false);
        wait(false);
      }
    }
  }
  useLayoutEffect(() => {
    // StrictMode may mount and dispose a subtree before its first read.
    let live = true;
    if (!initial)
      queueMicrotask(() => {
        if (live) void run({ op: "list" });
      });
    return () => {
      live = false;
      inFlight.current?.abort();
      inFlight.current = null;
    };
  }, []);
  const selected = data?.projects.find(
    (p) => p.project_id === data.selected_project_id,
  );
  const ready = selected?.state === "ACTIVE" && selected.project_id === opened;
  const projectRow = (p: Workspace["projects"][number]) =>
    data && (
      <button
        className="at-link"
        key={p.project_id}
        disabled={busy || p.state === "DISABLED"}
        onClick={() =>
          void run({
            op: "switch",
            project_id: p.project_id,
            expected_version: data.version,
          })
        }
      >
        <span className="ft-project-name">
          {p.name}
          <small>
            {status[p.state]} ·{" "}
            {p.links_stale ? "Проверьте подключения" : steps[p.step]}
          </small>
        </span>
        {p.state === "DISABLED"
          ? "Недоступен"
          : home
            ? "Продолжить"
            : selected === p
              ? "Выбран"
              : "Открыть"}
      </button>
    );
  const problem = error && (
    <section className="at-box" role="alert">
      <p>{error}</p>
      <button onClick={() => (create ? list() : void run({ op: "list" }))}>
        Проверить список
      </button>
    </section>
  );
  if (home) {
    const projects = data?.projects ?? [];
    const preview = selected
      ? [selected, ...projects.filter((p) => p !== selected)]
      : projects;
    return (
      <>
        <section className="at-hero">
          <h2>{projects.length ? "Ваши проекты" : "Ваше сообщество"}</h2>
          <p>
            {projects.length
              ? "Продолжите настройку проекта или создайте новый."
              : "В GENEZIS можно подключить группу Telegram, настроить ответы бота и управлять доступом участников."}
          </p>
          <button
            disabled={busy}
            onClick={() =>
              data
                ? home({ kind: "create", workspace: data, details: false })
                : open()
            }
          >
            ＋ Создать проект
          </button>
        </section>
        {problem}
        {!error && !data && <p role="status">Загружаем проекты…</p>}
        {preview.slice(0, 3).map(projectRow)}
        {data && projects.length > 0 && (
          <button
            className="at-link"
            disabled={busy}
            onClick={() =>
              home({ kind: "projects", workspace: data, details: false })
            }
          >
            Все проекты
          </button>
        )}
      </>
    );
  }
  if (problem) return problem;
  if (!data) return <p role="status">Загружаем проекты…</p>;
  if (create)
    return (
      <form
        className="at-box"
        onSubmit={(e) => {
          e.preventDefault();
          if (!name.trim() || busy) return;
          void run({
            op: "create",
            name: name.trim(),
            expected_version: data.version,
            idempotency_key: newIdempotencyKey("project"),
          });
        }}
      >
        <label>
          Название проекта
          <input
            name="name"
            required
            maxLength={120}
            value={name}
            onChange={(e) => rename(e.target.value)}
            aria-describedby="name-hint"
            placeholder="Например, Книжный клуб"
          />
        </label>
        <p id="name-hint">
          До 120 символов. Откройте созданный черновик и активируйте проект,
          чтобы подключить группу и бота.
        </p>
        <button disabled={busy || !name.trim()}>
          {busy ? "Создаём…" : "Создать проект"}
        </button>
      </form>
    );
  if (selected && details) {
    const order = Object.keys(steps) as Step[];
    const index = order.indexOf(selected.step);
    const jump = (step: Step) =>
      void run({
        op: "save",
        expected_version: data.version,
        project_id: selected.project_id,
        step,
        resource_id: selected.resource_id,
        binding_id: selected.binding_id,
      });
    return (
      <>
        <button
          className="at-link"
          disabled={busy}
          onClick={() => {
            setOpened(null);
            show(false);
          }}
        >
          ← Все проекты
        </button>
        <section className="at-box">
          <h2>{selected.name}</h2>
          <p>{status[selected.state]}</p>
          <p role="status">
            Шаг {index + 1} из 4 · {steps[selected.step]}
          </p>
          <progress
            aria-label="Текущий шаг настройки"
            max={4}
            value={index + 1}
          />
          <p>{instructions[selected.step]}</p>
          {selected.state === "STAGED" && (
            <p>
              Активация не подтверждена. Активируйте проект, чтобы подключить
              группу и бота.
            </p>
          )}
          {selected.state !== "DISABLED" && !ready && (
            <button
              disabled={busy}
              onClick={() =>
                void run({
                  op: "activate",
                  project_id: selected.project_id,
                  expected_version: data.version,
                })
              }
            >
              {activating
                ? "Открываем проект…"
                : selected.state === "STAGED"
                  ? "Активировать проект"
                  : "Открыть проект"}
            </button>
          )}
          {ready && (
            <p role="status">
              Проект открыт. Активация завершена. Подключение группы и бота
              проверяется отдельно.
            </p>
          )}
          {index < 3 && (
            <button disabled={busy} onClick={() => jump(order[index + 1])}>
              Далее · {steps[order[index + 1]]}
            </button>
          )}
          {index > 0 && (
            <button disabled={busy} onClick={() => jump(order[index - 1])}>
              Предыдущий шаг
            </button>
          )}
        </section>
        {ready && selected.step !== "commands" && (
          <ProjectConnection key={selected.project_id} project={selected} />
        )}
        {ready && selected.step === "commands" && (
          <CommandGroups key={selected.project_id} project={selected} />
        )}
      </>
    );
  }
  return (
    <>
      <button onClick={open}>＋ Создать проект</button>
      <h2>Личные проекты</h2>
      {data.projects.length === 0 && <p>Личных проектов пока нет.</p>}
      {data.projects.map(projectRow)}
      <button
        className="at-link"
        disabled={busy}
        onClick={() => void run({ op: "list" })}
      >
        Обновить список
      </button>
      {shared}
    </>
  );
}
