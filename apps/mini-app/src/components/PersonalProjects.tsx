import { CommandGroups } from "./CommandGroups";
import { useDraft } from "./sessionDraft";
import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { newIdempotencyKey } from "../api/client";
import {
  personalProjects,
  steps as projectSteps,
  type Command,
  type Step,
  type Workspace,
} from "../api/ftProjects";
import { ProjectConnection } from "./ProjectConnection";

const steps = { ...projectSteps, resource: "Группа" };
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
  opened?: string;
};

export function PersonalProjects({
  home,
  onActivated,
  initial,
  create,
  open,
  list,
  shared,
}: {
  onActivated?: (projectId: string, communityId: string) => void;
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
  const [opened, setOpened] = useState<string | null>(initial?.opened ?? null);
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
      let next = await personalProjects(cmd, controller.signal);
      if (controller.signal.aborted) return;
      if (cmd.op === "switch" || cmd.op === "activate") {
        const before = data?.projects.find(
          (p) => p.project_id === cmd.project_id,
        );
        if (!before) throw Error();
        const guided = before.connection_assurance === "DEVICE_ED25519_V1";
        let expected = cmd.expected_version;
        if (cmd.op === "switch") {
          const after = next.projects.find(
            (p) => p.project_id === cmd.project_id,
          );
          if (
            !after ||
            after.state === "DISABLED" ||
            after.community_id !== before.community_id ||
            ((home || guided) && next.version !== expected + 1)
          )
            throw Error();
          // Only reopen an existing device session on the user's Continue click.
          // First activation always requires its own explicit action.
          if (guided) {
            if (
              after.state !== "ACTIVE" ||
              after.connection_assurance !== before.connection_assurance
            )
              throw Error();
            expected = next.version;
            next = await personalProjects(
              {
                op: "activate",
                project_id: after.project_id,
                expected_version: expected,
              },
              controller.signal,
            );
            if (controller.signal.aborted) return;
          }
        }
        let sessionProject: string | undefined;
        if (cmd.op === "activate" || guided) {
          const active = next.projects.find(
            (p) => p.project_id === cmd.project_id,
          );
          if (
            !active ||
            active.state !== "ACTIVE" ||
            active.community_id !== before.community_id ||
            (guided &&
              active.connection_assurance !== before.connection_assurance) ||
            next.version !== expected + (before.state === "STAGED" ? 1 : 0)
          )
            throw Error();
          sessionProject = active.project_id;
          setOpened(active.project_id);
          if (active.connection_assurance === "DEVICE_ED25519_V1")
            onActivated?.(active.project_id, active.community_id);
        }
        if (home) {
          home({
            kind: "projects",
            workspace: next,
            details: true,
            opened: sessionProject,
          });
          return;
        }
        show(true);
      }
      set(next);
      if (cmd.op === "create") {
        rename("");
        list();
      }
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
            op:
              p === selected && p.connection_assurance ? "activate" : "switch",
            project_id: p.project_id,
            expected_version: data.version,
          })
        }
      >
        <span className="ft-project-name">
          {p.name}
          <small>
            {status[p.state]} ·{" "}
            {p.links_stale
              ? "Проверьте подключения"
              : p.connection_assurance
                ? "Группа и бот"
                : steps[p.step]}
          </small>
        </span>
        {p.state === "DISABLED"
          ? "Недоступен"
          : home || p.connection_assurance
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
              ? "Настройте группы и ботов Telegram для своих проектов."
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
    const guided = selected.connection_assurance === "DEVICE_ED25519_V1";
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
          {!guided && (
            <>
              <p role="status">
                {status[selected.state]} · Шаг {index + 1} из 4 ·{" "}
                {steps[selected.step]}
              </p>
              <progress
                aria-label="Текущий шаг настройки"
                max={4}
                value={index + 1}
              />
            </>
          )}
          {selected.state === "STAGED" && (
            <p>
              Проект ещё не активирован. После активации можно подключить группу
              и бота.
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
        </section>
        {ready && (guided || selected.step !== "commands") && (
          <ProjectConnection key={selected.project_id} project={selected} />
        )}
        {ready && !guided && selected.step === "commands" && (
          <CommandGroups key={selected.project_id} project={selected} />
        )}
        {!guided && index < 3 && (
          <button disabled={busy} onClick={() => jump(order[index + 1])}>
            Следующий шаг · {steps[order[index + 1]]}
          </button>
        )}
        {!guided && index > 0 && (
          <button
            className="at-link"
            style={{ justifyContent: "center" }}
            disabled={busy}
            onClick={() => jump(order[index - 1])}
          >
            Предыдущий шаг
          </button>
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
