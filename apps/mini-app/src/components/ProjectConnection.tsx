import { ProjectFactor } from "./ProjectFactor";
import { BotTransfer } from "./BotTransfer";
import { BotIntakeStatus } from "./BotIntakeStatus";
import { BotLifecycle } from "./BotLifecycle";
import { useEffect, useId, useRef, useState, type FormEvent } from "react";
import {
  isApiError,
  callContract,
  newRequestId,
  newIdempotencyKey,
} from "../api/client";
import {
  readResources,
  readCustodyStatus,
  listBindings,
} from "../api/management";
import type { PersonalProject } from "../api/ftProjects";
import type {
  ManagedResourceItem,
  CustodyReceiptStatusItem,
  BotBindingItem,
} from "../api/types";
import { ConnectedBotCard } from "./ConnectedBotCard";
import { CommandGroups } from "./CommandGroups";
import { useI18n } from "../i18n";
import { useDraft } from "./sessionDraft";

import { useSession } from "../state/sessionContext";
import {
  bindDevice,
  confirmDevice,
  DeviceError,
  prepareDevice,
  proveDevice,
} from "../api/ftConnection";

// https://core.telegram.org/api/links#message-links and /api/bots/ids
// Never retain a pasted URL in the draft or submit it for signing.
function groupChatInput(raw: string): string | null {
  const text = raw.trim();
  if (text === "" || text === "-" || /^-[1-9][0-9]*$/.test(text)) return text;
  const match = /^(?:https:\/\/)?t\.me\/c\/([1-9]\d{0,11})\/(?:[1-9]\d*\/)?[1-9]\d*$/.exec(text);
  if (!match || Number(match[1]) > 997852516352) return null;
  return String(-(1_000_000_000_000 + Number(match[1])));
}

function fresh(value: unknown) {
  if (value == null) return false;
  const ms =
    typeof value === "number"
      ? value * 1000
      : typeof value === "string"
        ? Date.parse(value)
        : NaN;
  return Number.isFinite(ms) && ms > Date.now();
}

type Snapshot = {
  soleResource: boolean;
  resources: ManagedResourceItem[];
  groups: ManagedResourceItem[];
  history: readonly CustodyReceiptStatusItem[];
  receipts: readonly CustodyReceiptStatusItem[];
  bindings: readonly BotBindingItem[];
};
const secondary = {
  background: "var(--bg-canvas)",
  color: "var(--ink-primary)",
};
type Props = { project: PersonalProject };
const valid = (x: unknown): x is string => typeof x === "string" && !!x.trim();
const version = (x: unknown): x is number =>
  Number.isSafeInteger(x) && Number(x) > 0;

export function ProjectConnection({ project, panelRef }: Props & { panelRef?: React.Ref<HTMLElement> }) {
  const en = useI18n().locale === "en";
  const { subjectId, sessionId, operatorUI } = useSession();
  const [resumeCommand, setResumeCommand] = useState<string>();
  const [commands, showCommands] = useState(false);
  const guided = project.connection_assurance === "DEVICE_ED25519_V1";
  const [snapshot, set] = useState<Snapshot>();
  const [failed, fail] = useState(false);
  const [revision, reload] = useState(0);
  const [choice, pick] = useState("");
  const { project_id, community_id } = project;
  useEffect(() => {
    let live = true;
    fail(false);
    set(undefined);
    Promise.all([
      readResources(project_id),
      readCustodyStatus(project_id),
      listBindings(project_id),
    ])
      .then(([resources, status, bindings]) => {
        if (!live) return;
        const groups = resources.result.items.filter(
          (g) => g.community_id === community_id && g.resource_type === "GROUP" &&
            (!guided || g.role === "PRIMARY"),
        );
        if (
          !groups.every(
            (g) => valid(g.resource_id) && valid(g.name) && version(g.version),
          ) ||
          !Array.isArray(status.result.receipts) ||
          !status.result.receipts.every((r) => r && valid(r.resource_id)) ||
          !Array.isArray(bindings.result.items) ||
          !bindings.result.items.every(
            (b) =>
              b.project_id === project_id &&
              valid(b.binding_id) &&
              valid(b.bot_id) &&
              valid(b.primary_resource_id) &&
              version(b.version),
          )
        )
          throw Error();
        set({
          // Count the unfiltered project, including resources outside this community.
          soleResource: resources.result.next_cursor === null && resources.result.items.length === 1 &&
            bindings.result.next_cursor === null &&
            bindings.result.items.filter(b => b.binding_state !== "DISABLED").length === 1,
          resources: resources.result.items.filter(r =>
            r.community_id === community_id && valid(r.resource_id) && valid(r.name) &&
            (r.resource_type === "GROUP" || r.resource_type === "CHANNEL"),
          ),
          groups,
          history: status.result.receipts,
          // Keep the selected receipt stable while the owner reviews the request.
          receipts: project.connection_assurance
            ? status.result.receipts.filter((r) => fresh(r.expires_at))
            : status.result.receipts,
          bindings: bindings.result.items,
        });
      })
      .catch(() => {
        if (live) fail(true);
      });
    return () => {
      live = false;
    };
  }, [
    project_id,
    community_id,
    revision,
    guided,
    project.connection_assurance,
    subjectId,
    sessionId,
  ]);
  const group =
    snapshot?.groups.find((g) => g.resource_id === choice) ??
    ((project.connection_assurance &&
      snapshot?.groups.find((g) => g.role === "PRIMARY")) ||
      snapshot?.groups[0]);
  const refresh = () => reload((n) => n + 1);
  function backToConnection(context?: string, resource?: string) {
    setResumeCommand(context);
    if (resource) pick(resource);
    set(undefined);
    refresh();
    showCommands(false);
  }
  if (guided && commands)
    return (
      <section data-r4-level="commands">
        <button data-r4-back
          className="r4-back"
          onClick={() => backToConnection()}
        >
          {en ? "← Back to connection" : "← К подключению"}
        </button>
        <CommandGroups project={project} resumeContext={resumeCommand}
          onCheckRights={backToConnection} />
      </section>
    );
  return (
    <section className="at-box ft-command" ref={panelRef} tabIndex={panelRef ? -1 : undefined}>
      <h2>{snapshot && group && snapshot.bindings.some(b =>
        b.primary_resource_id === group.resource_id && b.binding_state === "ACTIVE")
          ? (en ? "Group and bot" : "Группа и бот") : (en ? "Connect a group and bot" : "Подключение группы и бота")}</h2>
      {failed ? (
        <p role="alert">
          {en
            ? "Could not check project connections. Refresh or reopen the project."
            : "Не удалось проверить подключения проекта. Обновите данные или откройте проект заново."}
        </p>
      ) : !snapshot ? (
        <p role="status">
          {en ? "Checking connections…" : "Проверяем подключения…"}
        </p>
      ) : (
        <>
          {group && guided && snapshot.groups.length === 1 ? (
            <p>
              {en ? "Group ·" : "Группа ·"} {group.name}
            </p>
          ) : (
            group && (
              <label>
                {en ? "Project group" : "Группа проекта"}
                <select
                  value={group.resource_id}
                  onChange={(e) => pick(e.target.value)}
                >
                  {snapshot.groups.map((g) => (
                    <option value={g.resource_id} key={g.resource_id}>
                      {g.name}
                    </option>
                  ))}
                </select>
              </label>
            )
          )}
          {guided && group && operatorUI && subjectId && <BotIntakeStatus
            key={JSON.stringify([sessionId, subjectId, project_id, group.resource_id, revision])}
            en={en} tenant={project_id}
            history={snapshot.history.filter(r => r.resource_id === group.resource_id && valid(r.intake_request_id))} />}
          <ConnectionStep
            project={project}
            group={group}
            snapshot={snapshot}
            deviceOwner={operatorUI ? subjectId : null}
            key={JSON.stringify([
              subjectId,
              sessionId,
              operatorUI,
              project.project_id,
              project.community_id,
              project.authority_version,
              project.connection_assurance,
              group?.resource_id,
              project.connection_assurance_unavailable,
            ])}
            openCommands={() => showCommands(true)}
            returningToCommands={!!resumeCommand && group?.resource_id === choice}
            refresh={refresh}
          />
        </>
      )}
      {(failed || snapshot) && (
        <button className="r4-secondary"
          style={guided && !failed ? secondary : undefined}
          onClick={refresh}
        >
          {en ? "Refresh connections" : "Обновить подключения"}
        </button>
      )}
    </section>
  );
}

const russianActions = {
  "resource.register": "Зарегистрировать группу",
  "custody.intake": "Передать токен бота",
  "binding.stage": "Подготовить привязку",
  "resource.control.verify": "Проверить права бота",
  "binding.activate": "Активировать привязку",
};
type Action = keyof typeof russianActions;
const connectionSteps: Record<Action, number> = {
  "resource.register": 1,
  "custody.intake": 2,
  "binding.stage": 3,
  "resource.control.verify": 4,
  "binding.activate": 5,
};
const englishActions: Record<Action, string> = {
  "resource.register": "Register group",
  "custody.intake": "Submit bot token",
  "binding.stage": "Prepare bot connection",
  "resource.control.verify": "Check bot permissions",
  "binding.activate": "Activate bot connection",
};

const errors = {
  expired: [
    "Время подтверждения истекло. Обновите подключения.",
    "Confirmation expired. Refresh connections.",
  ],
  receipt: [
    "Срок квитанции истёк. Обновите подключения и передайте токен заново.",
    "The token receipt expired. Refresh connections and submit the token again.",
  ],
  unsupported: [
    "Устройство не поддерживает Ed25519 или недоступно защищённое хранилище браузера. Откройте проект на поддерживаемом устройстве.",
    "Ed25519 or secure browser storage is unavailable. Open the project on a supported device.",
  ],
  mismatch: [
    "Не удалось подтвердить устройство. Откройте проект в том же браузере на привязанном устройстве. Ключ не заменён.",
    "Device verification failed. Use the same browser on the linked device. The key was not replaced.",
  ],
  access: [
    " Проверьте также доступ и версию проекта.",
    " Also check your access and the project version.",
  ],
  resourceQuota: [
    "Достигнут лимит ресурсов проекта. Проверьте тариф в разделе «Профиль» → «Тариф и лимиты».",
    "The project resource limit has been reached. Check your plan under Profile → Plan and limits.",
  ],
  rejected: [
    "Операция отклонена. Проверьте права и обновите подключения.",
    "Action denied. Check your permissions and refresh connections.",
  ],
  unknown: [
    "Результат операции не подтверждён. Обновите подключения перед новой попыткой.",
    "The outcome is unknown. Refresh connections before trying again.",
  ],
  signing: [
    "Результат подтверждения неизвестен. Действие не отправлено. Обновите подключения на привязанном устройстве.",
    "Confirmation status is unknown. The action was not sent. Refresh connections on the linked device.",
  ],
  failed: [
    "Подтверждение не получено. Проверьте доступ и данные, затем обновите подключения.",
    "Confirmation failed. Check your access and details, then refresh connections.",
  ],
} as const;

type ConnectionError = Exclude<keyof typeof errors, "access"> | "deviceAccess";

// The device API supplies Russian messages without machine-readable error codes.
function deviceError(message: string): ConnectionError {
  if (message === errors.unsupported[0]) return "unsupported";
  if (message === errors.mismatch[0]) return "mismatch";
  if (message === errors.mismatch[0] + errors.access[0]) return "deviceAccess";
  if (message === errors.receipt[0]) return "receipt";
  return "failed";
}

function errorText(error: ConnectionError, en: boolean) {
  const i = en ? 1 : 0;
  return error === "deviceAccess"
    ? errors.mismatch[i] + errors.access[i]
    : errors[error][i];
}
type Request = {
  scope: { kind: string; tenant_id: string };
  request_id: string;
  idempotency_key: string;
  expected_version: number;
  input: Record<string, string | number>;
};
type Pending = {
  request: Request;
  challenge: string;
  expires: number;
  device?: Awaited<ReturnType<typeof prepareDevice>>;
  proof?: string;
  approval?: string;
};
type Result = Record<string, unknown>;

function BotPermissionSummary({ group, en }: { group: ManagedResourceItem; en: boolean }) {
  const rights = [
    { value: group.is_administrator, label: en ? "Group administrator" : "Администратор группы" },
    { value: group.can_invite_users, label: en ? "Invite users" : "Приглашение участников" },
  ];
  const missing = rights.filter(right => right.value === false);
  const unknown = rights.filter(right => typeof right.value !== "boolean");
  if (!missing.length && !unknown.length) return null;
  return (
    <>
      {missing.length > 0 && (
        <div role="status">
          <strong>{en ? "Missing bot permissions" : "Каких прав не хватает боту"}</strong>
          <ul style={{ margin: 0, paddingInlineStart: 20 }}>
            {missing.map(right => <li key={right.label}>{right.label}</li>)}
          </ul>
        </div>
      )}
      {unknown.length > 0 && (
        <p>{en ? "Not yet verified" : "Пока не проверено"} — {unknown.map(right => right.label).join(", ")}.</p>
      )}
    </>
  );
}

function BotPermissions({ group, en, active = false }: { group: ManagedResourceItem; en: boolean; active?: boolean }) {
  return (
    <div className="stack-sm text-sm" data-testid="bot-permissions">
      <BotPermissionSummary group={group} en={en} />
      <p>
        {en
          ? "Open the group in Telegram. Tap its name, then Edit → Administrators → Add Admin. Find your bot by @username. If already listed, select it."
          : "Откройте группу в Telegram. Нажмите на название → Изменить → Администраторы → Добавить администратора. Найдите бота по @имени или выберите его в списке."}
      </p>
      <p>
        {active ? (en
          ? "Save the permission to invite users. Refresh connections to see the last recorded status."
          : "Сохраните право приглашать участников. Обновите подключения, чтобы увидеть последние сохранённые данные.") : en
          ? "Enable Invite Users and save. Return here to confirm the check."
          : "Разрешите приглашать участников и сохраните изменения. Вернитесь сюда и подтвердите проверку."}
      </p>
    </div>
  );
}

// A negative observation can update the resource version. Reload it before
// another signed request. Only the existing verified projection opens step 5.
function observedMissingRight(result: Result, group: ManagedResourceItem, activeCheck: boolean) {
  const rights = result.bot_rights;
  return result.resource_id === group.resource_id && (result.state === "VERIFIED" || (activeCheck && result.state === "ACTIVE")) &&
    valid(result.evidence_id) && version(result.version) && result.version > group.version &&
    rights !== null && typeof rights === "object" &&
    "is_administrator" in rights && typeof rights.is_administrator === "boolean" &&
    "can_invite_users" in rights && typeof rights.can_invite_users === "boolean" &&
    (!rights.is_administrator || !rights.can_invite_users);
}

function ConnectionStep({
  project,
  group,
  snapshot,
  deviceOwner,
  openCommands,
  returningToCommands,
  refresh,
}: Props & {
  group?: ManagedResourceItem;
  snapshot: Snapshot;
  deviceOwner: string | null;
  openCommands: () => void;
  returningToCommands: boolean;
  refresh: () => void;
}) {
  const en = useI18n().locale === "en";
  const labels = en ? englishActions : russianActions;
  const [unknownIntake, rememberIntake] = useState<string>();
  const [outcome, finish] = useState<"rotate" | "disconnect" | "unknown" | "released" | "accepted">();
  const tokenHintId = useId();
  const { runtimeEnvironment } = useSession();
  const chatHintId = useId();
  const [selectedReceipt, selectReceipt] = useState("");
  const [manage, setManage] = useState<"transfer" | "maintenance">();
  const [recheck, setRecheck] = useState(false);
  const [invalidChat, setInvalidChat] = useState(false);
  const deviceMode = project.connection_assurance === "DEVICE_ED25519_V1";
  const [name, rename] = useDraft(`group:${project.project_id}`);
  const [chat, changeChat] = useDraft(
    `chat:${project.project_id}:${group?.resource_id ?? ""}`,
  );
  const [busy, wait] = useState(false);
  const [error, fail] = useState<ConnectionError | null>(null);
  const [phase, setPhase] = useState<
    "input" | "bind" | "sign" | "prove" | "approval" | "unknown"
  >("input");
  // The exact confirmed request is needed for proof and consumption. Never put it in drafts or storage.
  const pending = useRef<Pending | null>(null);
  const mounted = useRef(true);
  const inFlight = useRef(false);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      pending.current = null;
    };
  }, []);
  useEffect(() => {
    const active = pending.current;
    if (!active || busy) return;
    const timer = window.setTimeout(
      () => {
        if (pending.current !== active || inFlight.current) return;
        pending.current = null;
        setPhase("unknown");
        fail("expired");
      },
      Math.max(0, active.expires - Date.now()),
    );
    return () => window.clearTimeout(timer);
  }, [phase, busy]);
  const binding =
    group &&
    snapshot.bindings.find(
      (b) =>
        b.primary_resource_id === group.resource_id &&
        b.binding_state !== "DISABLED",
    );
  const candidates = snapshot.receipts.filter(
      (r) =>
        r.resource_id === group?.resource_id &&
        (!deviceMode || (!r.binding_id && valid(r.bot_id) && r.bot_identity === "TELEGRAM_GET_ME")) &&
        r.receipt_usable === true &&
        r.receipt_state === "STORED" &&
        r.purpose === "STAGE" &&
        valid(r.custody_receipt_id) &&
        version(r.receipt_version),
    );
  const receipt = candidates.find(r => r.custody_receipt_id === selectedReceipt) ??
    (!deviceMode || candidates.length === 1 ? candidates[0] : undefined);
  const verified =
    !recheck && group &&
    ["VERIFIED", "ACTIVE"].includes(group.state) &&
    valid(group.evidence_id) &&
    (!deviceMode ||
      (group.is_administrator === true && group.can_invite_users === true));
  if (
    deviceMode &&
    (!deviceOwner ||
      project.state !== "ACTIVE" ||
      project.links_stale ||
      !version(project.authority_version))
  )
    return (
      <p role="alert">
        {en
          ? "Sign in with Telegram and open an active personal project."
          : "Откройте активный личный проект после входа через Telegram."}
      </p>
    );
  if (deviceMode && group && group.role !== "PRIMARY")
    return (
      <p role="alert">
        {en
          ? "Select the main group for this project."
          : "Выберите основную группу проекта."}
      </p>
    );
  if (outcome) return <section>
    <p role="status">{outcome === "unknown"
      ? (en ? "Outcome unknown. Refresh before retrying." : "Результат неизвестен. Обновите данные перед повтором.")
      : outcome === "released"
        ? (en ? "Source disabled. Activate the staged bot in the destination project." : "Исходная привязка отключена. Активируйте бота в целевом проекте.")
      : outcome === "accepted"
        ? (en ? "Transfer accepted. Binding active." : "Перенос принят. Привязка активна.")
      : outcome === "rotate"
        ? (en ? "Token replaced. Telegram status unverified." : "Токен заменён. Статус в Telegram не проверен.")
        : (en ? "Bot disconnected locally. Telegram status unknown." : "Бот отключён от проекта. Состояние в Telegram неизвестно.")}</p>
    {unknownIntake && <BotIntakeStatus tenant={project.project_id} en={en} original={unknownIntake} history={[]} />}
    <button onClick={refresh}>{en ? "Refresh status" : "Обновить данные"}</button>
  </section>;
  if (deviceMode && group && !binding && snapshot.bindings.some(b =>
    b.primary_resource_id === group.resource_id && b.binding_state === "DISABLED"))
    return <p role="status">{en
      ? "Bot disconnected from this group locally. Telegram status unknown."
      : "Бот отключён от этой группы в проекте. Состояние в Telegram неизвестно."}</p>;
  const card = deviceMode && binding && (
    <>
      <ConnectedBotCard en={en} binding={binding} bindings={snapshot.bindings} resources={snapshot.resources} />
      {deviceOwner && binding.binding_state === "ACTIVE" && !project.connection_assurance_unavailable &&
        <div className="r4-section">
          {group && version(binding.credential_epoch) && version(binding.binding_epoch) && version(group.version) &&
            <button className="r4-secondary" onClick={() => setManage("maintenance")}>
              {en ? "Token and disconnection" : "Токен и отключение"}</button>}
          <button className="r4-secondary" onClick={() => setManage("transfer")}>
            {en ? "Transfer bot" : "Перенос бота"}</button>
        </div>}
    </>
  );
  if (manage && deviceOwner && binding?.binding_state === "ACTIVE" && !project.connection_assurance_unavailable)
    return <section data-r4-level="bot-action" className="r4-section">
      <button type="button" className="r4-back" data-r4-back onClick={() => setManage(undefined)}>
        {en ? "← Bot" : "← К боту"}</button>
      <h3>{manage === "transfer" ? (en ? "Transfer bot" : "Перенос бота") :
        (en ? "Token and disconnection" : "Токен и отключение")}</h3>
      <p>{project.name} · {en ? "Bot" : "Бот"} <bdi>{binding.bot_id}</bdi></p>
      {manage === "transfer" && <BotTransfer binding={binding} en={en} finish={finish} />}
      {manage === "maintenance" && group &&
        !project.connection_assurance_unavailable && version(binding.credential_epoch) &&
        version(binding.binding_epoch) && version(group.version) &&
        <BotLifecycle key={JSON.stringify([binding.binding_id, binding.version, group.version])}
          binding={binding} group={group} receipts={snapshot.receipts}
          soleResource={snapshot.soleResource && group.state === "ACTIVE"}
          subject={deviceOwner} en={en} finish={finish} rememberIntake={rememberIntake} />}
    </section>;
  const activeChat = deviceMode && deviceOwner && !project.connection_assurance_unavailable &&
    binding?.binding_state === "ACTIVE" && group?.role === "PRIMARY" &&
    version(group.version) && group.provider_chat_id && /^-[1-9]\d*$/.test(group.provider_chat_id)
      ? group.provider_chat_id : undefined;
  const activeCheck = !!activeChat && recheck;
  const groupName = group?.name?.trim();
  const knownCheck = activeCheck && binding && groupName &&
    (phase === "input" || pending.current?.request.input.provider_chat_id === activeChat);
  const checkIdentity = knownCheck && binding && (
    <div style={{ overflowWrap: "anywhere" }}>
      <p>{en ? "Project" : "Проект"} · <bdi>{project.name}</bdi></p>
      <p>{en ? "Connected bot for group" : "Подключённый бот группы"} «<bdi>{groupName}</bdi>»</p>
      <details>
        <summary style={{ cursor: "pointer", paddingBlock: 12 }}>
          {en ? "Bot and chat IDs" : "Идентификаторы бота и чата"}
        </summary>
        <div>{en ? "Bot" : "Бот"} · <bdi>{binding.bot_id}</bdi></div>
        <div>{en ? "Chat" : "Чат"} · <bdi>{activeChat}</bdi></div>
      </details>
    </div>
  );
  const checkAgain = activeChat && (
    <div className="stack-sm">
      <p>{en
        ? "If a command is refused, the last permissions check may have expired. Check again, then retry the command."
        : "Если команда отклонена, срок действия последней проверки прав мог истечь. Проверьте права ещё раз и повторите команду."}</p>
      <button type="button" className="r4-secondary" onClick={() => setRecheck(true)}>
        {en ? "Check permissions again" : "Повторно проверить права"}
      </button>
    </div>
  );
  if (binding?.binding_state === "ACTIVE" && !activeCheck)
    return verified && deviceMode ? (
      <>
        <p role="status">
          {en
            ? "Group connected. The last check confirmed administrator and invite permissions."
            : "Группа подключена. При последней проверке подтверждены права администратора и приглашения участников."}
        </p>
        <button type="button" className="r4-primary" onClick={openCommands}>
          {returningToCommands
            ? (en ? "Back to group commands" : "Вернуться к командам группы")
            : (en ? "Go to commands" : "Перейти к командам")}
        </button>
        {checkAgain}
        {card}
      </>
    ) : verified ? (
      <p role="status">
        {en
          ? `Group connected. Bot ${binding.bot_id} is active. Go to commands.`
          : `Группа подключена. Привязка бота ${binding.bot_id} активна. Перейдите к командам.`}
      </p>
    ) : (
      <>
        <p role="alert">
          {en
            ? "The connection is active, but bot permissions are unverified."
            : "Привязка активна, но права бота не подтверждены."}
        </p>
        {checkAgain}
        {card}
        {deviceMode && group && <BotPermissions group={group} en={en} active />}
      </>
    );
  if (project.connection_assurance_unavailable)
    return (
      <p role="status">
        {en
          ? "Ask a platform administrator to set up action confirmation before connecting your group and bot."
          : "Чтобы подключить группу и бота, попросите администратора платформы настроить подтверждение действий."}
      </p>
    );
  if (binding && binding.binding_state !== "STAGED" && !activeCheck)
    return (
      <p role="alert">
        {en
          ? "Check the bot connection status."
          : "Проверьте состояние привязки."}
      </p>
    );
  const repeatCheck = deviceMode && verified && group && (
    <button type="button" disabled={busy} style={secondary} onClick={() => {
      changeChat(group.provider_chat_id ?? "");
      setRecheck(true);
    }}>{en ? "Check permissions again" : "Повторно проверить права"}</button>
  );
  if (deviceMode && !binding && candidates.length > 1 && !receipt)
    return <section className="stack-sm">
      <h3>{en ? "Choose the verified bot to stage" : "Выберите проверенного бота для привязки"}</h3>
      {candidates.map(r => <button key={r.custody_receipt_id} type="button"
        onClick={() => selectReceipt(r.custody_receipt_id)}>
        {en ? "Bot" : "Бот"} {r.bot_id} · {en ? "valid until" : "до"} {new Date(r.expires_at).toLocaleString(en ? "en-GB" : "ru-RU")}
      </button>)}
    </section>;
  if (deviceMode && binding && verified && group?.evidence_id &&
      "transfer_pending" in binding && binding.transfer_pending === true)
    return <>{card}<BotTransfer binding={binding} evidence={group.evidence_id} en={en} finish={finish} />{repeatCheck}</>;
  const baseAction: Action = !group
    ? "resource.register"
    : !binding
      ? receipt
        ? "binding.stage"
        : "custody.intake"
      : verified
        ? "binding.activate"
        : "resource.control.verify";
  const canRenew = deviceMode && baseAction === "resource.control.verify" && binding?.binding_state === "STAGED";
  const renewing = canRenew && !!pending.current?.request.input.recheck_binding_id;
  const action: Action = renewing ? "custody.intake" : baseAction;
  if (action === "custody.intake" && runtimeEnvironment !== "pilot" && runtimeEnvironment !== "synthetic")
    return <p role="alert">{en ? "Connection mode unavailable." : "Режим подключения не определён."}</p>;
  const renewLabel = en ? "Recheck bot" : "Заново проверить бота";
  const actionLabel = renewing ? renewLabel : labels[action];
  const command_id = `CR-01.${action}.v1`;
  const scope = { kind: "TENANT", tenant_id: project.project_id };
  function createRequest(form: FormData, action: Action = baseAction): Request {
    let input: Request["input"];
    switch (action) {
      case "resource.register":
        input = {
          community_id: project.community_id,
          name: name.trim(),
          ...(deviceMode ? {} : { resource_type: "GROUP" }),
        };
        break;
      case "custody.intake":
        input = canRenew ? {
          purpose: "STAGE",
          resource_id: group!.resource_id,
          recheck_binding_id: binding!.binding_id,
        } : {
          resource_id: group!.resource_id,
          purpose: "STAGE",
          token: String(form.get("token") ?? "").trim(),
        };
        break;
      case "binding.stage":
        input = {
          resource_id: group!.resource_id,
          custody_receipt_id: receipt!.custody_receipt_id,
          expected_receipt_version: receipt!.receipt_version,
        };
        break;
      case "resource.control.verify":
        input = {
          resource_id: group!.resource_id,
          provider_chat_id: activeChat ?? chat.trim(),
        };
        break;
      case "binding.activate":
        input = {
          intent: "BINDING",
          binding_id: binding!.binding_id,
          verification_id: group!.evidence_id!,
        };
        break;
    }
    return {
      request_id: newRequestId("ft-setup"),
      idempotency_key: newIdempotencyKey("ft-setup"),
      scope,
      expected_version:
        action === "binding.activate"
          ? binding!.version
          : (group?.version ?? (deviceMode ? project.authority_version! : 1)),
      input,
    };
  }
  function confirmed(r: Result) {
    switch (action) {
      case "resource.register":
        return (
          valid(r.resource_id) &&
          r.community_id === project.community_id &&
          r.resource_type === "GROUP" &&
          (!deviceMode || r.role === "PRIMARY") &&
          r.state === "STAGED" &&
          version(r.version)
        );
      case "custody.intake":
        return (
          r.state === "STORED" &&
          (!deviceMode || fresh(r.expires_at)) &&
          r.receipt_usable === true &&
          valid(r.custody_receipt_id) &&
          valid(r.bot_id) &&
          version(r.receipt_version)
        );
      case "binding.stage":
        return (
          r.resource_id === group?.resource_id &&
          r.custody_receipt_id === receipt?.custody_receipt_id &&
          r.bot_id === receipt?.bot_id &&
          (!deviceMode || (r.resource_version === group?.version && valid(r.operation_id))) &&
          r.state === "STAGED" &&
          valid(r.binding_id) &&
          version(r.version)
        );
      case "resource.control.verify":
        return (
          r.resource_id === group?.resource_id &&
          (r.state === "VERIFIED" || (activeCheck && r.state === "ACTIVE")) &&
          (!deviceMode || (group && r.version === group.version + 1 && r.evidence_id !== group.evidence_id)) &&
          (!deviceMode ||
            (r.bot_rights != null &&
              typeof r.bot_rights === "object" &&
              "is_administrator" in r.bot_rights &&
              r.bot_rights.is_administrator === true &&
              "can_invite_users" in r.bot_rights &&
              r.bot_rights.can_invite_users === true)) &&
          valid(r.evidence_id) &&
          version(r.version)
        );
      case "binding.activate":
        return (
          r.binding_id === binding?.binding_id &&
          r.intent === "BINDING" &&
          r.state === "ACTIVE" &&
          (!deviceMode || (!!binding && r.version === binding.version + 1)) &&
          version(r.version)
        );
    }
  }
  async function prepareConfirmation(request: Request, command: string) {
    if (!deviceOwner) throw Error();
    const device = await prepareDevice(deviceOwner, project.project_id);
    if (!mounted.current) return;
    const challenge = await confirmDevice(device, command, request);
    if (!mounted.current) return;
    pending.current = { request, ...challenge };
    setPhase(challenge.enrolling ? "bind" : "sign");
  }
  async function renewReceipt() {
    if (!canRenew || inFlight.current) return;
    inFlight.current = true;
    wait(true);
    fail(null);
    try {
      await prepareConfirmation(createRequest(new FormData(), "custody.intake"), "CR-01.custody.intake.v1");
    } catch (cause) {
      if (mounted.current) {
        setPhase("unknown");
        fail(cause instanceof DeviceError ? deviceError(cause.message) : "failed");
      }
    } finally {
      inFlight.current = false;
      if (mounted.current) wait(false);
    }
  }
  async function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (inFlight.current || phase === "unknown") return;
    const form = new FormData(e.currentTarget);
    for (const field of e.currentTarget.querySelectorAll<HTMLInputElement>(
      "input[type=password]",
    ))
      field.value = "";
    inFlight.current = true;
    wait(true);
    fail(null);
    let sent = false;
    try {
      const checkReceipt = () => {
        if (
          deviceMode &&
          action === "binding.stage" &&
          !fresh(receipt?.expires_at)
        )
          throw new DeviceError(errors.receipt[0]);
      };
      checkReceipt();
      const current = pending.current;
      if (phase !== "input" && (!current || current.expires <= Date.now()))
        throw Error();
      if (deviceMode && phase === "input" && deviceOwner) {
        await prepareConfirmation(createRequest(form), command_id);
        return;
      }
      if (deviceMode && phase === "bind" && current?.device) {
        await bindDevice(current.device);
        if (mounted.current) setPhase("sign");
        return;
      }
      if (deviceMode && phase === "sign" && current?.device) {
        current.proof = await proveDevice(
          current.device,
          command_id,
          current.request,
          current.challenge,
          current.expires,
          () => mounted.current,
        );
        if (!mounted.current) return;
        checkReceipt();
      }
      if (
        current?.proof &&
        ((phase === "approval" && current.approval && !deviceMode) ||
          (deviceMode && phase === "sign"))
      ) {
        sent = true;
        const result = await callContract<Result>(
          command_id,
          {
            ...current.request,
            security_references: {
              proof_id: current.proof,
              ...(deviceMode ? {} : { approval_ids: [current.approval] }),
            },
          },
          { mutation: true },
        );
        if (!mounted.current) return;
        if (result.request_id !== current.request.request_id) throw Error();
        if (deviceMode && action === "resource.control.verify" && group &&
            observedMissingRight(result.result, group, activeCheck)) {
          pending.current = null;
          refresh();
          return;
        }
        if (!confirmed(result.result)) throw Error();
        pending.current = null;
        if (action === "resource.register") rename("");
        if (action === "resource.control.verify" && !activeCheck) changeChat("");
        refresh();
        return;
      }
      if (deviceMode) throw Error();
      const request = current?.request ?? createRequest(form);
      const input = current
        ? {
            op: "prove",
            command_id,
            request,
            challenge_id: current.challenge,
            factor_id: String(form.get("factor")).trim(),
            credential: form.get("credential"),
          }
        : { op: "confirm", command_id, request };
      const { result: r } = await callContract<Result>(
        "CR-14.assurance.establish.v1",
        { request_id: newRequestId("ft-confirm"), scope, input },
        { mutation: true },
      );
      if (!mounted.current) return;
      const deadline =
        typeof r.expires_at === "number"
          ? r.expires_at * 1000
          : typeof r.expires_at === "string"
            ? Date.parse(r.expires_at)
            : NaN;
      if (!Number.isFinite(deadline) || deadline <= Date.now()) throw Error();
      const expires = Math.min(deadline, Date.now() + 15 * 60 * 1000);
      if (
        !current &&
        r.next_action === "PROVE" &&
        valid(r.challenge_id) &&
        valid(r.intent_id)
      ) {
        pending.current = { request, challenge: r.challenge_id, expires };
        setPhase("prove");
      } else if (
        current &&
        r.next_action === "APPROVE" &&
        r.approval_status === "PENDING" &&
        valid(r.approval_id) &&
        valid(r.proof_id) &&
        r.reference_id === r.proof_id
      ) {
        pending.current = {
          ...current,
          expires,
          proof: r.proof_id,
          approval: r.approval_id,
        };
        setPhase("approval");
      } else throw Error();
    } catch (cause) {
      if (!mounted.current) return;
      if (deviceMode && sent && action === "custody.intake") rememberIntake(pending.current?.request.request_id);
      pending.current = null;
      setPhase("unknown");
      if (sent && action === "resource.register" && isApiError(cause) &&
          cause.httpStatus === 403 && cause.code === "QUOTA_EXCEEDED") {
        fail("resourceQuota");
        return;
      }
      fail(
        cause instanceof DeviceError
          ? deviceError(cause.message)
          : deviceMode &&
              (sent || (canRenew && !renewing)) &&
              isApiError(cause) &&
              (cause.httpStatus === 403 || cause.httpStatus === 409)
            ? "rejected"
            : sent
              ? "unknown"
              : deviceMode && phase === "sign"
                ? "signing"
                : "failed",
      );
    } finally {
      inFlight.current = false;
      if (mounted.current) wait(false);
    }
  }
  const step = connectionSteps[baseAction];
  const cancelButton = (phase === "bind" ||
        phase === "sign" ||
        phase === "prove" ||
        phase === "approval") && (
        <button
          type="button"
          style={deviceMode ? secondary : undefined}
          disabled={busy}
          onClick={() => {
            pending.current = null;
            setPhase("input");
          }}
        >
          {en ? "Cancel action" : "Отменить действие"}
        </button>
      );
  return (
    <form className="r4-form stack-md" onSubmit={submit} autoComplete="off">
      {deviceMode && !activeCheck && (
        <div role="status" data-testid="connection-step" style={{ display: "flex", alignItems: "center", gap: 12 }}>
          <strong className="text-sm">
            {en ? `Step ${step} of 5` : `Шаг ${step} из 5`}
          </strong>
          <span aria-hidden="true" style={{ display: "flex", flex: 1, gap: 4 }}>
            {[1, 2, 3, 4, 5].map(n => (
              <span key={n} style={{
                flex: 1, height: 4, borderRadius: 4,
                background: "var(--accent-primary)", opacity: n <= step ? 1 : 0.2,
              }} />
            ))}
          </span>
        </div>
      )}
      <h3>{actionLabel}</h3>
      {phase === "input" && action === "binding.activate" && repeatCheck}
      {phase === "input" && deviceMode && action === "binding.stage" && candidates.length > 1 &&
        <button type="button" disabled={busy} style={secondary} onClick={() => selectReceipt("")}>
          {en ? "Choose another bot" : "Выбрать другого бота"}
        </button>}
      {phase === "input" && activeCheck && (
        <>
          {checkIdentity || <p>{en ? "Bot" : "Бот"} {binding?.bot_id} · {en ? "Chat" : "Чат"} {activeChat}</p>}
          <button type="button" disabled={busy} style={secondary} onClick={() => setRecheck(false)}>
            {en ? "Back to connection" : "К подключению"}
          </button>
        </>
      )}
      {phase === "input" && !activeCheck && deviceMode && action === "resource.control.verify" && binding &&
        <p>{en ? "Bot ID" : "ID бота"} · <bdi>{binding.bot_id}</bdi>. {en
          ? "For a transfer, release the binding from the source project before activating here."
          : "Если переносите бота, сначала выполните перенос из исходного проекта, затем активируйте привязку здесь."}</p>}
      {phase === "input" && action === "resource.register" && (
        <label>
          {en ? "Group or supergroup name" : "Название группы или супергруппы"}
          <input
            disabled={busy}
            required
            maxLength={120}
            placeholder={en ? "For example, Book club" : "Например, Книжный клуб"}
            value={name}
            onChange={(e) => rename(e.target.value)}
          />
        </label>
      )}
      {deviceMode && phase === "input" && action !== "custody.intake" && (
        <p>
          {action === "resource.register" && (
            <>
              {en
                ? "This saves the name in your project. At step 4, enter the chat ID or paste a private supergroup message link."
                : "Название сохранится в проекте. На шаге 4 укажите ID чата или вставьте ссылку на сообщение из закрытой супергруппы."}{" "}
            </>
          )}
          {action === "binding.stage" && (
            <>
              {en
                ? `Token accepted. Prepare to connect bot ${receipt?.bot_id} to the group.`
                : `Токен принят. Подготовьте привязку бота ${receipt?.bot_id} к группе.`}{" "}
            </>
          )}
          {action === "binding.activate" && (
            <>
              {en
                ? "Bot permissions verified. Activate the connection to access commands."
                : "Права бота проверены. Активируйте привязку, чтобы перейти к командам."}{" "}
            </>
          )}
          {en
            ? "Confirm this action on your device."
            : "Подтвердите действие на своём устройстве."}
        </p>
      )}
      {phase === "input" && action === "custody.intake" && (
        <>
          <p id={tokenHintId} role="note">
            {runtimeEnvironment === "pilot"
              ? (en ? "Live connection via secure form. Make the bot a group administrator with permission to invite members. Never send the token in chat."
                : "Реальное подключение через защищённую форму. Назначьте бота администратором группы с правом приглашать участников. Не отправляйте токен в чат.")
              : (en ? "Test mode. Only synthetic values are allowed. Never enter a Telegram token."
                : "Тестовый режим. Только синтетические значения. Не вводите токен Telegram.")}
          </p>
          <label>
            {runtimeEnvironment === "pilot" ? (en ? "Telegram bot token" : "Токен бота Telegram")
              : (en ? "Synthetic test value" : "Синтетическое тестовое значение")}
            <input disabled={busy} type="password" name="token" aria-describedby={tokenHintId}
              required autoComplete="new-password" autoCapitalize="none" spellCheck={false} />
          </label>
        </>
      )}
      {phase === "input" && !activeCheck && action === "resource.control.verify" && (
        <div>
          {deviceMode && group && <BotPermissions group={group} en={en} />}
          {!deviceMode && (
            <p>{en ? "Make the bot a group admin." : "Назначьте бота администратором группы."}</p>
          )}
          <label>
            {en ? "Telegram chat ID or message link" : "ID чата Telegram или ссылка на сообщение"}
            <input
              disabled={busy}
              required
              pattern="-[1-9][0-9]*"
              aria-describedby={chatHintId}
              aria-invalid={invalidChat}
              value={chat}
              onChange={(e) => {
                const id = groupChatInput(e.target.value);
                setInvalidChat(id === null);
                changeChat(id ?? "");
              }}
            />
          </label>
          <p id={chatHintId} className="text-sm" role={invalidChat ? "alert" : undefined}>
            {invalidChat
              ? en
                ? "Use a negative chat ID or a t.me/c/ message link. Invite links won’t work."
                : "Нужен ID с минусом или ссылка на сообщение t.me/c/. Приглашение не подойдёт."
              : en
                ? "Copy a message link in your private supergroup and paste it here. The field will show the chat ID."
                : "В закрытой супергруппе скопируйте ссылку на сообщение и вставьте сюда. В поле появится ID чата."}
          </p>
        </div>
      )}
      {deviceMode &&
        phase === "input" && !activeCheck &&
        action === "resource.control.verify" && (
          <label style={{ display: "flex", alignItems: "center", gap: 12 }}>
            <input
              type="checkbox"
              required
              disabled={busy}
              style={{ flex: "0 0 22px", width: 22, height: 22, margin: 0 }}
            />
            {en
              ? "I am an admin of this Telegram group. The bot is an admin and can invite members."
              : "Я администратор этой группы Telegram. Бот назначен администратором с правом приглашать участников."}
          </label>
        )}
      {phase === "bind" && (
        <div className="stack-sm" style={{ overflowWrap: "anywhere" }}>
          <strong>
            {en
              ? `Link this browser to “${project.name}”?`
              : `Привязать этот браузер к проекту «${project.name}»?`}
          </strong>
          <p>
            {en
              ? "The private key stays on this device. Confirm the action on the next screen to finish linking."
              : "Закрытый ключ останется на устройстве. Чтобы завершить привязку, подтвердите действие на следующем экране."}
          </p>
          <p className="text-sm">
            <strong>{en ? "Important. " : "Важно. "}</strong>
            {en
              ? "If you switch browsers or clear browser data, you’ll need to recover access."
              : "Если смените браузер или очистите его данные, придётся восстановить доступ."}
          </p>
        </div>
      )}
      {phase === "sign" && checkIdentity}
      {phase === "sign" && (
        <p>
          {!knownCheck && (en
            ? `Project “${project.name}”, group “${group?.name ?? pending.current?.request.input.name}”.`
            : `Проект «${project.name}», группа «${group?.name ?? pending.current?.request.input.name}».`)}
          {!knownCheck && action === "resource.control.verify" && (
            <>
              {" "}
              {en ? "Chat" : "Чат"}{" "}
              {pending.current?.request.input.provider_chat_id}.
            </>
          )}
          {!knownCheck && binding && (
            <>
              {" "}
              {en ? "Bot" : "Бот"} {binding.bot_id}.
            </>
          )}
          {action === "binding.stage" && (
            <>
              {" "}
              {en ? "Bot" : "Бот"} {receipt?.bot_id}.
            </>
          )}{" "}
          {en
            ? "When you confirm, your device will sign the request and send it immediately."
            : "После подтверждения устройство подпишет запрос, и действие будет отправлено сразу."}
        </p>
      )}
      {phase === "prove" && (
        <>
          <ProjectFactor key={project.project_id} project={project.project_id} en={!!en} busy={busy} />
          <label>
            {en ? "Confirmation code" : "Код подтверждения"}
            <input
              disabled={busy}
              required
              name="credential"
              type="password"
              autoComplete="one-time-code"
            />
          </label>
        </>
      )}
      {phase === "approval" && (
        <p>
          {en
            ? `Wait for an authorized reviewer to approve request ${pending.current?.approval}, then proceed.`
            : `Дождитесь одобрения запроса ${pending.current?.approval} уполномоченным проверяющим. Затем выполните действие.`}
        </p>
      )}
      {error && <p role="alert">{errorText(error, en)}</p>}
      {deviceMode && action === "resource.control.verify" && error === "rejected" && group && (
        <div className="stack-sm text-sm">
          <p>{en
            ? "This check did not confirm which permissions are missing. Check the bot’s admin status and Invite Users permission."
            : "Проверка не уточнила, каких прав не хватает. Проверьте статус администратора и право приглашать участников."}</p>
          {group.provider_chat_id === (activeChat ?? chat.trim()) && valid(group.evidence_id) &&
            (group.is_administrator === false || group.can_invite_users === false) && (
              <div>
                <small>{en ? "Last saved check for this group" : "Последняя сохранённая проверка этой группы"}</small>
                <BotPermissionSummary group={group} en={en} />
              </div>
            )}
        </div>
      )}
      {canRenew && !renewing && (phase === "input" || error === "rejected") && (
        <div className="stack-sm text-sm">
          <p>{en
            ? "The bot receipt may have expired while you were setting permissions. Recheck the same bot without entering its token, then check permissions again."
            : "Пока вы настраивали права, срок квитанции мог истечь. Заново проверьте того же бота без ввода токена, затем повторите проверку прав."}</p>
          <button type="button" disabled={busy} style={secondary} onClick={renewReceipt}>
            {renewLabel}
          </button>
        </div>
      )}
      {unknownIntake && <BotIntakeStatus tenant={project.project_id} en={en} original={unknownIntake} history={[]} />}
      {!deviceMode && cancelButton}
      {phase !== "unknown" && (
        <button
          className="r4-primary" key={phase}
          disabled={busy || (action === "resource.register" && !name.trim())}
        >
          {busy
            ? en
              ? "Checking…"
              : "Проверяем…"
            : phase === "bind"
              ? en
                ? "Link device"
                : "Привязать устройство"
              : phase === "sign"
                ? (en ? "Confirm: " : "Подтвердить: ") + actionLabel
                : phase === "input"
                  ? deviceMode && action === "resource.control.verify" &&
                    (group?.is_administrator === false || group?.can_invite_users === false)
                    ? (en ? "Check permissions again" : "Проверить права ещё раз")
                    : en
                    ? "Request confirmation"
                    : "Запросить подтверждение"
                  : phase === "prove"
                    ? en
                      ? "Confirm action"
                      : "Подтвердить действие"
                    : labels[action]}
        </button>
      )}
      {phase === "input" && action === "custody.intake" && runtimeEnvironment === "pilot" &&
        <details data-testid="bot-token-help">
          <summary style={{minHeight:44,cursor:"pointer"}}>{en ? "How to create a bot or find its token" : "Как создать бота или найти токен"}</summary>
          <p>{en ? "For an existing bot, send /mybots to @BotFather and choose the bot → API Token."
            : "Если бот уже есть, отправьте @BotFather команду /mybots и выберите бота → API Token."}</p>
          <p>{en ? "For a new bot, use /newbot. Choose a name and a username ending in bot."
            : "Для нового бота отправьте /newbot. Задайте название и имя пользователя с окончанием bot."}</p>
          <a href="https://t.me/BotFather" target="_blank" rel="noopener noreferrer"
            referrerPolicy="no-referrer" style={{display:"inline-flex",minHeight:44,alignItems:"center",textDecoration:"underline"}}>
            {en ? "Open @BotFather" : "Открыть @BotFather"} ↗
          </a>
        </details>}
      {deviceMode && cancelButton}
      {phase === "input" && !activeCheck && card}
    </form>
  );
}
