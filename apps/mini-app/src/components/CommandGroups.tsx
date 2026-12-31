import {callContract,newRequestId} from "../api/client";
import {CommandCatalog,type CommandRank} from "./CommandCatalog";
import {toggleBuiltin, type CatalogChange} from "../api/ftCommands";
import { R3Title } from "./R3";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { PersonalMigrationView } from "../screens/PersonalMigrationView";
import {
  commands,
  keywordPrefix, welcome, validButtons, sameButtons,
  triggerLabel,
  validName,
  validReply,
  type Target,
  type Change,
  type Revision,
} from "../api/ftCommands";
import { readResources, listBindings } from "../api/management";
import type { PersonalProject } from "../api/ftProjects";
import { commandListDenied, useCommandWatch } from "./useCommandWatch";
import { useSession } from "../state/sessionContext";
import { useI18n } from "../i18n";
import { useHome } from "../state/homeContext";
import { PersonalRuleEditor, PersonalRulePreparation } from "../screens/RulesView";
import { PersonalModerationView } from "../screens/ModerationView";
import { useDraft } from "./sessionDraft";

type Group = {
  context: string;
  label: string;
  target: Target;
  bot: string;
  observable: boolean;
};
async function loadGroups(project_id: string, community_id: string, sessionKey: string | null, ru: boolean) {
  return Promise.all([readResources(project_id), listBindings(project_id)])
  .then(([resources, bindings]) => {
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
        context: JSON.stringify([sessionKey, project_id, community_id, group.resource_id,
          group.provider_chat_id, b.binding_id, b.bot_id]),
        bot: b.bot_id,
        observable:
          !!b.bot_id?.trim() &&
          !!b.custody_receipt_id?.trim() &&
          Number.isSafeInteger(b.binding_epoch) &&
          b.binding_epoch > 0 &&
          Number.isSafeInteger(b.credential_epoch) &&
          b.credential_epoch > 0 &&
          group.is_administrator === true &&
          /^-[1-9][0-9]*$/.test(group.provider_chat_id ?? ""),
        label: `${group.name?.trim() || (ru ? "Группа Telegram" : "Telegram group")} · №${options.length + 1}`,
        target: {
          project_id,
          binding_id: b.binding_id,
          resource_id: group.resource_id,
        },
      });
    }
    return options;
  });
}

export function CommandGroups({ project, resumeContext, onCheckRights, history }: {
  history?: boolean;
  project: PersonalProject;
  resumeContext?: string;
  onCheckRights?: (context: string, resource: string) => void;
}) {
  const resume = useRef(resumeContext);
  const { sessionKey, subjectId, operatorUI, authenticated, loading } = useSession();
  const { locale } = useI18n();
  const [panel, show] = useState<"commands" | "rules" | "moderation" | "migration">("commands");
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
    show("commands");
    loadGroups(project_id, community_id, sessionKey, locale === "ru")
      .then(options => {
        if (!active) return;
        set(options);
        const previous = options.find(g => g.context === resume.current);
        if (previous) pick(previous.target.binding_id);
        else if (options.length===1) pick(options[0].target.binding_id);
        resume.current = undefined;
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
  }, [project_id, community_id, revision, sessionKey]);
  const group = groups.find((g) => g.target.binding_id === selected);
  const connected = group?.observable && !loading && project.state === "ACTIVE" && !project.links_stale;
  return (
    <>
      <section className="at-box ft-command">
        <h2>Команды группы</h2>
        {status ? (
          <p role="status">{status}</p>
        ) : (
          <label>
            Привязанная группа
            <select value={selected} onChange={(e) => { show("commands"); pick(e.target.value); }}>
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
      {group && connected && sessionKey && subjectId && authenticated && operatorUI && (
        <section className="at-box ft-command" key={JSON.stringify([sessionKey, group.target])}>
          <label>
            {locale === "ru" ? "Управление группой" : "Group tools"}
            <select value={panel} onChange={(e) => show(e.target.value as typeof panel)}>
              <option value="commands">{locale === "ru" ? "Команды" : "Commands"}</option>
              <option value="rules">{locale === "ru" ? "Правила" : "Rules"}</option>
              <option value="moderation">{locale === "ru" ? "Модерация" : "Moderation"}</option>
              <option value="migration">{locale === "ru" ? "Оформление участников" : "Member onboarding"}</option>
            </select>
          </label>
          {panel === "migration" && <PersonalMigrationView locale={locale} subjectId={subjectId}
            project={project} resourceId={group.target.resource_id} bindingId={group.target.binding_id} />}
          {panel === "rules" && <PersonalRuleEditor locale={locale} subjectId={subjectId}
            projectId={project_id} resourceId={group.target.resource_id} />}
          {panel === "moderation" && <PersonalModerationView locale={locale} subjectId={subjectId}
            projectId={project_id} communityId={community_id} resourceId={group.target.resource_id} />}
        </section>
      )}
      {group && sessionKey && authenticated && operatorUI && (panel === "commands" || !connected) && (
        <Editor
          key={group.context}
          history={history}
          context={group.context}
          checkRights={onCheckRights && (() => onCheckRights(group.context, group.target.resource_id))}
          target={group.target}
          groupLabel={group.label}
          bot={group.bot}
          scope={sessionKey}
          observable={
            group.observable &&
            !loading &&
            project.state === "ACTIVE" &&
            !project.links_stale
          }
        />
      )}
    </>
  );
}

type View = Awaited<ReturnType<typeof commands>>;
const actions = {
  save: "Сохранение",
  enable: "Включение",
  disable: "Отключение",
  delete: "Удаление",
};
const date = (n: number) => new Date(n * 1000).toLocaleString("ru-RU");
// Match the shell's diagnostics grant and the server's tenant-owner check.
export function useQueueAccess(project: string) {
  const { homeContext, activeProject } = useHome();
  const { operatorUI, authenticated, subjectId } = useSession();
  return operatorUI && authenticated && homeContext?.subject_id === subjectId &&
    homeContext?.diagnostics_permitted === true && activeProject?.project_id === project &&
    activeProject.presentation_role === "OWNER" && activeProject.state === "ACTIVE";
}

function Editor({
  history,
  context,
  checkRights,
  groupLabel,
  target,
  bot,
  scope,
  observable,
}: {
  target: Target;
  history?: boolean;
  context: string;
  checkRights?: () => void;
  groupLabel: string;
  bot: string;
  scope: string;
  observable: boolean;
}) {
  const [data, set] = useState<View>();
  const [ranks, setRanks] = useState<CommandRank[]>();
  useEffect(()=>{
    const controller=new AbortController();
    const {signal}=controller;
    setRanks(undefined);
    void callContract<{templates:CommandRank[];groups:{id:string}[]}>("CR-08.moderation.ranks.read.v1",
      {request_id:newRequestId(),scope:{kind:"TENANT",tenant_id:target.project_id},input:{}},
      {mutation:false,signal}).then(({result})=>{
        if (!signal.aborted && result.groups.some(g=>g.id===target.resource_id) &&
          result.templates.length===3 && result.templates.every(r=>typeof r.name==="string" && Array.isArray(r.commands)
            && Number.isSafeInteger(r.mute_seconds) && Number.isSafeInteger(r.ban_seconds))) setRanks(result.templates);
      }).catch(()=>{ /* Keep unavailable rank metadata separate from the command list. */ });
    return ()=>controller.abort();
  },[target.project_id,target.resource_id,scope]);
  const [busy, wait] = useState(true);
  const [error, fail] = useState("");
  const [notice, notify] = useState("");
  const [deniedOp, setDeniedOp] = useState<"save" | "list">();
  const [draft, write] = useDraft(`command:${context}`);
  const {
    name,
    reply,
    version, buttons = [],
  }: { name: string; reply: string; version: number; buttons?: string[] } = draft
    ? JSON.parse(draft)
    : { name: "", reply: "", version: 0 };
  const [screen, navigate] = useState<"list" | "form" | "history" | "diagnostics">(history?"history":"list");
  const diagnostic = useQueueAccess(target.project_id) && observable;
  const replyField = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    if (version) replyField.current?.focus();
  }, [version]);
  const greeting = name === welcome;
  const keyword = name.startsWith(keywordPrefix);
  const [deleting, confirmDelete] = useState("");
  const current = data?.commands.find((r) => r.name === name);
  const options = data?.commands.filter(r => r.enabled && r.name.startsWith("/")).map(r => r.name) ?? [];
  const unavailable = buttons.filter(key => !options.includes(key));
  const edited = (current?.reply !== reply || !sameButtons(current?.buttons, buttons)) &&
    validButtons(buttons) && !unavailable.length;
  const deleted = !current && data?.history.slice().reverse().find((r) => r.name === name);
  const changed = (current?.version ?? 0) !== version;
  const watch = useCommandWatch(target, bot, scope, set);
  const ru = useI18n().locale === "ru";
  const locked = busy || watch.running;
  const enabled = data?.commands.some((r) => r.enabled) || data?.catalog?.items.some(x=>x.enabled);
  useEffect(() => {
    if (!diagnostic) watch.stop();
  }, [diagnostic]);
  const flight = useRef<AbortController | null>(null);
  async function run(q: Change | CatalogChange, prior?: Revision, initial = false) {
    if (flight.current || watch.active.current) return;
    const controller = new AbortController();
    flight.current = controller;
    confirmDelete("");
    wait(true);
    fail("");
    setDeniedOp(undefined);
    notify("");
    try {
      if(q.op==="toggle"){
        const updated=await toggleBuiltin(target,q,controller.signal);
        if(!controller.signal.aborted){
          set(updated);
          notify("/"+q.item.name+(q.item.enabled?" отключена":" включена"));
        }
        return;
      }
      const view = await commands(target, q, prior, controller.signal);
      if (controller.signal.aborted) return;
      set(view);
      if (q.op === "list" && !initial) watch.refreshed();
      if (q.op !== "list") {
        if (q.op === "save") { write(""); navigate("list"); }
        if (q.name === welcome) {
          notify(({ save: "Приветствие сохранено.", enable: "Приветствие включено.",
            disable: "Приветствие отключено.", delete: "Приветствие удалено." })[q.op]);
        } else if (q.name.startsWith(keywordPrefix)) {
          const labels = {
            save: "Ответ сохранён.", enable: "Автоответ включён.",
            disable: "Автоответ отключён.", delete: "Автоответ удалён.",
          };
          notify(labels[q.op]);
        } else notify(
          q.op === "save"
            ? "Команда сохранена. Сохранение не отправляет ответ в Telegram. Проверьте, включена ли команда. Результат вызова смотрите в истории обработки."
            : q.op === "enable"
              ? "Команда включена."
              : q.op === "delete"
                ? "Команда удалена."
                : "Команда отключена.",
        );
      }
    } catch (e) {
      if (controller.signal.aborted) return;
      set(undefined);
      const code = e instanceof Error ? e.message : "";
      if (code === "403" && (q.op === "save" || q.op === "list")) setDeniedOp(q.op);
      fail(
        code === "409"
          ? "Версия изменилась. Сверьте черновик с текущей командой."
          : code === "403"
            ? q.op === "list"
              ? checkRights
                ? (ru ? "Команды недоступны. Возможно, пора проверить права бота."
                  : "Commands unavailable. The bot permissions may need a fresh check.")
                : commandListDenied(ru)
              : "Нет доступа. Проверьте права владельца и привязку бота."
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
    void run({ op: "list" }, undefined, true);
    return () => {
      flight.current?.abort();
      flight.current = null;
    };
  }, []);
  const deliveries = data?.operations
    .filter((e) => e.op === "reply")
    .sort((a, b) => b.at - a.at) ?? [];
  const totals = { SUCCESS: 0, PENDING: 0, UNKNOWN: 0, REFUSED_DISABLED: 0 };
  for (const entry of deliveries) totals[entry.status]++;
  return (
    <section className="stack-sm" data-r4-level={screen === "list" ? undefined : screen}>
      {screen !== "list" && <button type="button" className="r4-back btn btn-secondary" data-r4-back disabled={locked}
        onClick={() => navigate("list")}>← К командам</button>}
      {screen !== "list" && <p className="r4-hint">{groupLabel} · Бот {bot}</p>}
        {busy && <p role="status">Проверяем данные…</p>}
        {error && <p role="alert">{error}</p>}
        {(deniedOp === "list" || (deniedOp === "save" && draft)) && checkRights && (
          <div className="stack-sm">
            {draft && <p>{ru
              ? "Срок проверки прав мог истечь. Черновик остался в памяти. Проверьте права бота, вернитесь к командам и сверьте текст перед сохранением."
              : "The permissions check may have expired. Your draft is in memory. Check bot permissions, return to commands and review the draft before saving."}</p>}
            <button type="button" disabled={locked} onClick={checkRights}>
              {ru ? "Перейти к проверке прав" : "Go to permission check"}
            </button>
          </div>
        )}
        {notice && <p role="status">{notice}</p>}
      {!data && !busy && <button type="button" className="r4-secondary btn btn-secondary" onClick={() => void run({ op: "list" })}>Обновить команды и историю</button>}
      {screen === "diagnostics" && !diagnostic && <p role="alert">Доступ к диагностике не подтверждён.</p>}
      {screen === "diagnostics" && diagnostic && <section className="r4-card ft-command stack-sm">
        <h2>Диагностика очереди</h2>
        <strong>Обработка может отправить сообщение или выполнить включённое действие модерации в группе.</strong>
        {watch.message && (
          <p role="alert">
            {ru ? "Последняя проверка Telegram · " : "Last Telegram check · "}
            {watch.message}
          </p>
        )}
        {data && <small>{ru
          ? "Обработка берёт следующее обновление из очереди. Если отправка запрещена, уточните допуск у администратора платформы. Перед повторной попыткой проверьте историю обработки."
          : "Processing takes the next queued update. If sending is blocked, check access with the platform administrator. Review the history before retrying."}</small>}
        {observable && data && !watch.running && <>
          <button type="button" disabled={busy || watch.needsRefresh}
            onClick={() => { if (!flight.current) void watch.start(true); }}>
            {ru ? "Обработать одно обновление" : "Process one update"}
          </button>
        </>}
        {enabled && observable && (
          <>
            {watch.running ? (
              <button disabled={watch.stopping} onClick={watch.stop}>
                {watch.stopping
                  ? "Завершаем текущую проверку…"
                  : "Остановить наблюдение"}
              </button>
            ) : (
              <button
                disabled={busy || watch.needsRefresh}
                onClick={() => {
                  if (!flight.current) void watch.start();
                }}
              >
                Начать наблюдение
              </button>
            )}
          </>
        )}
        <button className="btn btn-secondary" disabled={locked} onClick={() => void run({ op: "list" })}>
          Обновить команды и историю
        </button>
        {observable && data && (
          <details>
            <summary style={{ cursor: "pointer", paddingBlock: 12 }}>
              {ru ? "Как работает наблюдение" : "How monitoring works"}
            </summary>
            <small>{ru
              ? "Бот может ответить на команду или личный запрос инструкции. Порядок задаёт Telegram."
              : "The bot may reply to a command or a private request for instructions, in Telegram queue order."}</small>
            <p>
              Бот может отвечать на команды и ключевые слова и приветствовать новых участников выбранной группы.
              Проверка каждые 5 секунд, пока экран открыт.
            </p>
          </details>
        )}
      </section>}
      {screen === "list" && data && <section className="stack-sm ft-command">
        {data.catalog ? <CommandCatalog ranks={ranks} {...data.catalog} group={groupLabel} locked={locked}
          toggle={q=>void run(q)} /> : <p>Встроенный каталог недоступен.</p>}
        <h2>Пользовательские команды</h2>
        {data && <small role="status">
          Включено · {data.commands.filter(r => r.enabled).length} из {data.commands.length}
          {watch.running && " · Идёт проверка"}
        </small>}
        <button type="button" className="r4-primary btn btn-primary" disabled={locked}
          onClick={() => navigate("form")}>{draft ? "Продолжить черновик" : "Создать команду"}</button>
        <button type="button" className="r4-secondary btn btn-secondary" onClick={() => navigate("history")}>История доставки и изменений</button>
        {data && !data.commands.length && (
          <p>Пользовательских команд пока нет. Новую команду нужно включить после сохранения.</p>
        )}
        {[false,true].map(auto=><section className="stack-sm" key={String(auto)}>
          {auto && <h3>Автоматические ответы</h3>}
          {!data.commands.some(r=>r.name.startsWith("/")!==auto) && auto && <p>Нет приветствий или ответов по ключевым словам.</p>}
          {data.commands.filter(r=>r.name.startsWith("/")!==auto).map((r) => (
          <article className="r4-card stack-xs" key={triggerLabel(r.name)}>
            <div><strong>{triggerLabel(r.name)}</strong> · {r.name.startsWith(keywordPrefix)
              ? (r.enabled ? "Автоответ включён" : "Автоответ отключён")
              : (r.enabled ? "Включена" : "Отключена")}</div>
            <p className="ft-reply">{r.reply}</p>
            <small>{groupLabel} · Все участники · Бот с правами администратора</small>
            <small>Пример · {r.name===welcome?"Вступление участника":r.name.startsWith(keywordPrefix)?r.name.slice(keywordPrefix.length):r.name}</small>
            {data.operations.filter(e=>e.op==="reply"&&e.name===r.name).slice(0,1).map(e=>
              <small key={e.operation_id}>Последний вызов · {e.status==="SUCCESS"?"Отправлено":e.status==="PENDING"?"Ожидание":e.status==="REFUSED_DISABLED"?"Отключено":"Не подтверждено"}</small>)}
            {!!r.buttons?.length && <p>Кнопки · {r.buttons.map(key =>
              options.includes(key) ? key : key + " (недоступна)").join(" · ")}</p>}
            <button
              className="btn btn-secondary" disabled={busy || !!draft}
              onClick={() => {
                navigate("form");
                write(
                  JSON.stringify({
                    name: r.name,
                    reply: r.reply, buttons: r.buttons,
                    version: r.version,
                  }),
                );
              }
              }
            >
              Изменить ответ
            </button>
            <details onToggle={e => { if (!e.currentTarget.open && deleting === r.operation_id) confirmDelete(""); }}>
              <summary>Управление · версия {r.version}</summary>
              <div className="stack-sm">
            <button role="switch" aria-checked={r.enabled} aria-label={triggerLabel(r.name)}
              className="btn btn-secondary" disabled={locked || name === r.name}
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
            {deleting === r.operation_id ? (
              <div>
                <p>Удалить {triggerLabel(r.name)}? История изменений и доставок сохранится.</p>
                <button className="r4-danger" disabled={locked || name === r.name}
                  onClick={() => void run({ op: "delete", name: r.name, expected_version: r.version }, r)}>
                  Подтвердить удаление
                </button>
                <button onClick={() => confirmDelete("")}>Отмена</button>
              </div>
            ) : (
              <button className="r4-danger" disabled={locked || name === r.name}
                onClick={() => confirmDelete(r.operation_id)}>
                {r.name === welcome ? "Удалить приветствие" : r.name.startsWith(keywordPrefix) ? "Удалить автоответ" : "Удалить команду"}
              </button>
            )}
              </div>
            </details>
          </article>
        ))}</section>)}
        <button className="btn btn-secondary" disabled={locked} onClick={() => void run({ op: "list" })}>
          Обновить команды и историю
        </button>
        {diagnostic && <button className="r4-secondary btn btn-secondary" type="button" onClick={() => navigate("diagnostics")}>Диагностика очереди</button>}
      </section>}
      {data && screen === "form" && (
        <form
          className="r4-form ft-command stack-sm"
          onSubmit={(e) => {
            e.preventDefault();
            if (
              !locked &&
              !changed &&
              edited &&
              validName(name) &&
              validReply(reply)
            )
              void run(
                { op: "save", name, reply, ...(buttons.length ? { buttons } : {}), expected_version: deleted ? deleted.version : version },
                current,
              );
          }}
        >
          <h2>{version ? "Изменить ответ" : greeting ? "Приветствие новых участников" : keyword ? "Новый автоответ" : "Новая команда"}</h2>
          {!version && (
            <label>
              Условие ответа
              <select
                disabled={locked}
                value={greeting ? "welcome" : keyword ? "keyword" : "command"}
                onChange={(e) => write(JSON.stringify({
                  name: e.target.value === "welcome" ? welcome : e.target.value === "keyword" ? keywordPrefix : "", reply, buttons, version,
                }))}
              >
                <option value="command">Команда со знаком /</option>
                <option value="welcome">Вступление новых участников</option>
                <option value="keyword">Ключевое слово целиком</option>
              </select>
            </label>
          )}
          {greeting ? <small>Одно приветствие на сообщение о вступлении людей в группу.
            Ботам приветствие не отправляется. После сохранения включите приветствие и наблюдение.
          </small> : <>
          <label>
            {keyword ? "Ключевое слово" : "Команда"}
            <input
              className="input" disabled={busy}
              readOnly={!!version}
              value={keyword ? name.slice(keywordPrefix.length) : name}
              placeholder={keyword ? "Привет" : "/help"}
              maxLength={keyword ? 128 : 33}
              onChange={(e) => {
                const value = e.target.value;
                if (!keyword && (value === welcome || value.startsWith(keywordPrefix))) return;
                write(JSON.stringify({ name: keyword ? keywordPrefix + value : value, reply, buttons, version }));
              }}
            />
          </label>
          {keyword ? (
            <small>
              От 1 до 64 букв или цифр. Сообщение должно совпасть целиком, включая регистр.
              Пробелы и знаки препинания отменяют совпадение. После сохранения включите
              автоответ и запустите наблюдение в выбранной группе.
            </small>
          ) : <small>После / допустимы от 1 до 32 символов — a–z, цифры и _.</small>}</>}
          <label>
            Ответ бота
            <textarea
              ref={replyField}
              disabled={busy}
              rows={4}
              value={reply}
              onChange={(e) =>
                write(JSON.stringify({ name, reply: e.target.value, buttons, version }))
              }
            />
          </label>
          <small>{Array.from(reply).length} / 1024</small>
          <fieldset disabled={locked}>
            <legend>Кнопки ответа · {buttons.length} / 4</legend>
            <small>Нажатие отправляет команду в группу. Выберите включённые команды в порядке показа.</small>
            {!options.length && <p>Сначала включите команду со знаком / в этой группе.</p>}
            {[...options, ...unavailable].map(key => (
              <label key={key}>
                <input type="checkbox" checked={buttons.includes(key)}
                  disabled={!buttons.includes(key) && buttons.length >= 4}
                  onChange={e => write(JSON.stringify({ name, reply, version,
                    buttons: e.target.checked ? [...buttons, key] : buttons.filter(k => k !== key),
                  }))} />
                {key}{unavailable.includes(key) && " (недоступна, снимите отметку)"}
              </label>
            ))}
          </fieldset>
          {reply && <section aria-label="Предпросмотр ответа">
            <strong>{ru ? "Предпросмотр без отправки" : "Preview without sending"}</strong>
            <p>{groupLabel} · {greeting ? (ru ? "При вступлении участника" : "When a member joins")
              : keyword ? (ru ? "При точном совпадении слова " : "When the word matches ") + name.slice(keywordPrefix.length)
              : (ru ? "При вызове " : "On command ") + name}</p>
            <p className="ft-reply">{reply}</p>
            {buttons.filter(k => options.includes(k)).map(key =>
              <div key={key}><button type="button" disabled>{key}</button></div>)}
          </section>}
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
                      JSON.stringify({ name, reply, buttons, version: current.version }),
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
          <p className="r4-hint">Сохранение не отправляет сообщение. Новую команду нужно включить отдельно.</p>
          <button className="r4-primary btn btn-primary"
            disabled={
              locked ||
              changed ||
              !validName(name) ||
              !validReply(reply) ||
              !edited
            }
          >
            {greeting ? "Сохранить приветствие" : keyword ? "Сохранить автоответ" : "Сохранить команду"}
          </button>
          {draft && (
            <button type="button" disabled={busy} onClick={() => { if (window.confirm("Сбросить изменения черновика?")) { write(""); navigate("list"); } }}>
              Сбросить черновик
            </button>
          )}
        </form>
      )}
      {screen === "history" && data && (
        <section className="r4-card ft-command stack-sm">
          <h2>История обработки команд</h2>
          {data?.catalog?.items.filter(i=>i.last).map(i=><p key={i.name}>/{i.name} · {i.last?.status==="SUCCESS"?"Выполнено":i.last?.status==="PENDING"?"Ожидание":"Не подтверждено"} · {new Date(i.last!.at*1000).toLocaleString()}</p>)}
          <p>{groupLabel}</p>
          <p>Проверка читает журнал группы и не отправляет сообщения.</p>
          <button type="button" disabled={locked} onClick={() => void run({ op: "list" })}>
            {busy ? "Проверяем журнал…" : "Проверить результат доставки"}
          </button>
          {deliveries.length > 0 && (
            <>
              <p role="status">
                Сообщений подтверждено · {totals.SUCCESS} · В обработке · {totals.PENDING}
                {" · "}Исход неизвестен · {totals.UNKNOWN} · Отказов · {totals.REFUSED_DISABLED}
              </p>
              <small>
                Сначала новые вызовы. Подтверждение Telegram относится только к указанному вызову.
                Данных о прочтении нет.
              </small>
            </>
          )}
          {!deliveries.length && !data.catalog?.items.some(i=>i.last) && (
            <p>
              Для выбранной группы пока нет записей об обработке команд.
            </p>
          )}
          {deliveries.map((e) => (
            <article key={e.operation_id}>
              <strong>
                {triggerLabel(e.name)} · v{e.version}
              </strong>
              <b data-phase={e.status}>
                {e.status === "SUCCESS"
                  ? "Telegram подтвердил создание сообщения"
                  : e.status === "REFUSED_DISABLED"
                    ? (e.name === welcome ? "Отказ · приветствие отключено" : e.name.startsWith(keywordPrefix) ? "Отказ · автоответ отключён" : "Отказ · команда отключена")
                    : e.status === "PENDING"
                      ? "В обработке · отправка не подтверждена"
                      : "Исход неизвестен · доставка не подтверждена"}
              </b>
              {e.status === "REFUSED_DISABLED" && <p>Бот не отправлял ответ на этот вызов.</p>}
              {e.status === "UNKNOWN" && (
                <p>Ответ мог дойти. Проверьте группу, чтобы не отправить его повторно.</p>
              )}
              <small>Начало обработки · {date(e.at)}</small>
              {e.finished_at !== null && e.status !== "REFUSED_DISABLED" && (
                <small>Результат записан · {date(e.finished_at)}</small>
              )}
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
                  {triggerLabel(r.name)} · v{r.version} · {actions[r.op]}
                </summary>
                <p>
                  {date(r.at)}
                </p>
                <p className="ft-reply">{r.reply}</p>
                {!!r.buttons?.length && <p>Кнопки · {r.buttons.join(" · ")}</p>}
              </details>
            ))}
        </section>
      )}
    </section>
  );
}

// The route only suggests a bot. Resolve its current binding from the authenticated project.
export function RuleAutomation({ tenant, community, subject, initialBotId, ru, renderRules }: {
  tenant: string; community: string; subject: string; initialBotId?: string; ru: boolean;
  renderRules: (resource: string, group: string, bot: string, dirty: { current: boolean }) => ReactNode;
}) {
  const { sessionKey, subjectId, authenticated, operatorUI, loading } = useSession();
  const { activeProject } = useHome();
  const allowed = !!sessionKey && !!subject && subjectId === subject && authenticated && operatorUI &&
    !!community && tenant.startsWith("ft-project-");
  const [groups, setGroups] = useState<Group[]>();
  const [failed, fail] = useState(false);
  const [selected, select] = useState("");
  const [revision, reload] = useState(0);
  const [panel, show] = useState<"rules" | "commands" | "moderation">("rules");
  const dirty = useRef(false);
  useEffect(() => {
    if (!allowed) return;
    let current = true;
    loadGroups(tenant, community, sessionKey, ru).then(options => {
      if (!current) return;
      const verified = options.filter(g => g.observable);
      if (new Set(verified.map(g => g.target.resource_id)).size !== verified.length ||
          new Set(verified.map(g => g.target.binding_id)).size !== verified.length) throw Error();
      const list = verified.filter(g => initialBotId === undefined || g.bot === initialBotId);
      setGroups(list);
      select(old => list.some(g => g.context === old) ? old : list.length === 1 ? list[0].context : "");
    }).catch(() => { if (current) fail(true); });
    return () => { current = false; };
  }, [allowed, tenant, community, sessionKey, initialBotId, revision, ru]);
  const group = groups?.find(g => g.context === selected);
  const leave = () => {
    if (dirty.current && !window.confirm(ru ? "Закрыть редактор? Несохранённые изменения будут потеряны."
      : "Close the editor? Unsaved changes will be lost.")) return false;
    dirty.current = false;
    return true;
  };
  if (!allowed) return <p role="status">{ru ? "Откройте активный проект." : "Open an active project."}</p>;
  return <section className="rule-automation stack-md">
    <div className="r4-automation-home stack-sm">
    <R3Title title={ru ? "Автоматизация" : "Automation"} help={ru
      ? "Выберите группу. Исполнитель определяется активной привязкой бота. Проверка черновика ничего не отправляет. Публикация требует отдельного подтверждения."
      : "Choose a group. Its active binding determines the bot. Preview sends nothing. Publishing requires separate confirmation."} />
    <div className="r4-card stack-sm">
      {failed ? <p role="alert">{ru ? "Не удалось однозначно проверить привязки." : "Could not verify unique bindings."}</p>
        : !groups ? <p role="status">{ru ? "Проверяем группы…" : "Checking groups…"}</p>
        : !groups.length ? <p role="status">{ru
          ? "Нет доступной группы. В разделе «Боты и группы» проверьте привязку и права администратора бота."
          : "No group available. Check the binding and bot administrator rights in Bots and groups."}</p>
        : <label className="stack-xs">{ru ? "Группа" : "Group"}
          <select className="select" data-testid="migration-group" value={group?.target.resource_id ?? ""}
            disabled={loading} onChange={e => {
              if (leave()) select(groups.find(g => g.target.resource_id === e.target.value)?.context ?? "");
            }}>
            <option value="">{ru ? "Выберите группу" : "Choose a group"}</option>
            {groups.map(g => <option key={g.context} value={g.target.resource_id}>{g.label}</option>)}
          </select>
        </label>}
      {group && <small>{ru ? "Бот " : "Bot "}{group.bot}
        {initialBotId !== undefined && (ru ? " · выбран в карточке бота" : " · selected on bot card")}</small>}
      <button type="button" className="btn btn-secondary" disabled={loading || (!failed && !groups)}
        onClick={() => { if (leave()) { fail(false); setGroups(undefined); reload(v => v + 1); } }}>
        {ru ? "Обновить группы" : "Refresh groups"}
      </button>
    </div>
    </div>
    {groups?.length === 0 && !failed && initialBotId === undefined &&
      activeProject?.project_id === tenant && activeProject.community_id === community &&
      activeProject.presentation_role === "OWNER" && activeProject.state === "ACTIVE" &&
      <PersonalRulePreparation projectId={tenant} projectName={activeProject.name} />}
    {group && sessionKey && <div key={group.context} className="stack-md">
      <div className="rule-tabs r4-tabs">
        {(["rules", "commands", "moderation"] as const).map((id, i) =>
          <button type="button" className="btn btn-secondary" key={id} aria-pressed={panel === id} onClick={() => show(id)}>
            {(ru ? ["Правила", "Команды", "Модерация"] : ["Rules", "Commands", "Moderation"])[i]}
          </button>)}
      </div>
      <div hidden={panel !== "rules"} >
        {renderRules(group.target.resource_id, group.label, group.bot, dirty)}
      </div>
      {panel === "commands" && <>
        <Editor context={group.context} groupLabel={group.label} scope={sessionKey}
          target={group.target} bot={group.bot} observable={!loading} />
      </>}
      {panel === "moderation" && <PersonalModerationView locale={ru ? "ru" : "en"} subjectId={subject}
        projectId={tenant} communityId={community} resourceId={group.target.resource_id} />}
    </div>}
  </section>;
}
