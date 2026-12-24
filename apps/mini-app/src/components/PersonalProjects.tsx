import { CommandGroups } from "./CommandGroups";
import { useDraft } from "./sessionDraft";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { newIdempotencyKey } from "../api/client";
import {
  personalProjects,
  steps,
  type Command,
  type Step,
  type Workspace,
} from "../api/ftProjects";
import { useHome } from "../state/homeContext";
import { SetupView } from "../screens/SetupView";

const instructions = {
  project:
    "Проверьте название. Дальше выберите группу или канал, которым хотите управлять.",
  resource:
    "Откройте ресурсы, зарегистрируйте группу или канал и подтвердите право управления. Сохранение шага не подтверждает права.",
  bot: "Добавьте бота в выбранный чат с нужными правами. Передайте токен только в защищённой форме подключения. Проверьте привязку к ресурсу.",
  commands:
    "Для команд нужен активный проект и привязанный бот с правами администратора группы. Проверяйте ответы в самом чате.",
};
const status = {
  ACTIVE: "Активен",
  STAGED: "Подготовка",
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
export function PersonalProjects({
  create,
  open,
  list,
  shared,
}: {
  create: boolean;
  open: () => void;
  list: () => void;
  shared: ReactNode;
}) {
  const home = useHome();
  const [data, set] = useState<Workspace | null>(null);
  const [busy, wait] = useState(true),
    [error, fail] = useState(""),
    [name, rename] = useDraft("projectName");
  const [details, show] = useState(false);
  const [panel, display] = useState(false);
  const inFlight = useRef<AbortController | null>(null);
  async function run(cmd: Command) {
    if (inFlight.current) return;
    const controller = new AbortController();
    inFlight.current = controller;
    wait(true);
    fail("");
    display(false);
    try {
      const next = await personalProjects(cmd, controller.signal);
      if (controller.signal.aborted) return;
      set(next);
      if (cmd.op === "create") {
        rename("");
        list();
      }
      if (cmd.op === "switch") show(true);
      if (cmd.op === "list") show(false);
    } catch (e) {
      if (!controller.signal.aborted) fail(explain(e, cmd.op !== "list"));
    } finally {
      if (inFlight.current === controller) {
        inFlight.current = null;
        wait(false);
      }
    }
  }
  useEffect(() => {
    void run({ op: "list" });
    return () => {
      inFlight.current?.abort();
      inFlight.current = null;
    };
  }, []);
  const selected = data?.projects.find(
    (p) => p.project_id === data.selected_project_id,
  );
  const linked =
    selected &&
    home.homeContext?.projects.find(
      (p) =>
        p.project_id === selected.project_id &&
        p.community_id === selected.community_id &&
        p.presentation_role === "OWNER",
    );
  const ready =
    linked &&
    home.activeProjectId === linked.project_id &&
    home.activeCommunityId === linked.community_id &&
    !home.lastError &&
    !home.isOffline;
  if (error)
    return (
      <section className="at-box" role="alert">
        <p>{error}</p>
        <button onClick={() => (create ? list() : void run({ op: "list" }))}>
          Проверить список
        </button>
      </section>
    );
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
          До 120 символов. После создания подключите ресурс и бота.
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
        <button className="at-link" onClick={() => show(false)}>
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
          {selected.state !== "ACTIVE" && (
            <p>
              Активация не подтверждена. Переход между шагами сохраняет только
              место в инструкции.
            </p>
          )}
          {selected.step !== "project" &&
            (ready ? (
              <button disabled={busy} onClick={() => display(!panel)}>
                {panel ? "Скрыть настройки" : "Открыть настройки"}
              </button>
            ) : linked ? (
              <button
                disabled={busy}
                onClick={() =>
                  void home.selectProject(
                    linked.project_id,
                    linked.community_id,
                  )
                }
              >
                Загрузить права проекта
              </button>
            ) : (
              <>
                <p>
                  Для подключения нужен доступ к настройкам сообщества. Он пока
                  не подтверждён.
                </p>
                <button onClick={() => void home.refreshHome()}>
                  Обновить права
                </button>
              </>
            ))}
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
        {selected.step === "commands" &&
          selected.state === "ACTIVE" &&
          !selected.links_stale && (
            <CommandGroups key={selected.project_id} project={selected} />
          )}
        {panel && ready && (
          <SetupView
            key={selected.project_id + selected.step}
            initialTab={
              selected.step === "resource"
                ? "resources"
                : selected.step === "bot"
                  ? "custody"
                  : "binding"
            }
            onBackHome={() => display(false)}
          />
        )}
      </>
    );
  }
  return (
    <>
      <button onClick={open}>＋ Создать проект</button>
      <h2>Личные проекты</h2>
      {data.projects.length === 0 && <p>Личных проектов пока нет.</p>}
      {data.projects.map((p) => (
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
          {selected === p ? "Выбран" : "Открыть"}
        </button>
      ))}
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
