import { ftRequest } from "./ftRequest";

export type Target = {
  project_id: string;
  binding_id: string;
  resource_id: string;
};
type Action = "save" | "enable" | "disable" | "delete";
type Event = {
  name: string;
  version: number;
  at: number;
  operation_id: string;
};
export type Revision = Event & {
  op: Action;
  reply: string;
  buttons?: string[];
  enabled: boolean;
  actor: string;
};
type Delivery = Event & {
  op: "reply";
  revision_id: string;
  status: "SUCCESS" | "PENDING" | "UNKNOWN" | "REFUSED_DISABLED";
  message_id: number | null;
  finished_at: number | null;
};
type RecordChange = Event & { op: Action; actor: string; status: "SUCCESS" };
type View = Target & {
  catalog?: {items: CatalogItem[]; reports: [number,number][]};
  commands: Revision[];
  history: Revision[];
  operations: (RecordChange | Delivery)[];
};
export type Change =
  | { op: "list" }
  | { op: "save"; name: string; reply: string; buttons?: string[]; expected_version: number }
  | { op: "enable" | "disable" | "delete"; name: string; expected_version: number };
const text = (v: unknown): v is string => typeof v === "string" && !!v.trim();
export const welcome = "event:new_chat_members";
export const sameButtons = (a: string[] = [], b: string[] = []) =>
  a.length === b.length && a.every((key, i) => key === b[i]);
export const validButtons = (keys: string[] = []) => Array.isArray(keys) && keys.length <= 4 &&
  new Set(keys).size === keys.length && keys.every(k => typeof k === "string" && /^\/[a-z0-9_]{1,32}$/.test(k));
export const keywordPrefix = "keyword:";
export const triggerLabel = (name: string) =>
  name === welcome ? "Приветствие новых участников" : name.startsWith(keywordPrefix) ? `Слово «${name.slice(keywordPrefix.length)}»` : name;
export const validName = (v: string) =>
  text(v) && (v === welcome || /^\/[a-z0-9_]{1,32}$/.test(v) ||
    (v.startsWith(keywordPrefix) &&
      /^[\p{Alphabetic}\p{Number}]{1,64}$/u.test(v.slice(keywordPrefix.length))));
export const validReply = (v: string) =>
  text(v) && !v.includes("\0") && Array.from(v).length <= 1024;
const positive = (n: unknown): n is number =>
  Number.isSafeInteger(n) && Number(n) > 0;
const time = (n: unknown) => positive(n) && n < 8640000000000;
function validEvent(e: Event) {
  return (
    e &&
    validName(e.name) &&
    positive(e.version) &&
    time(e.at) &&
    text(e.operation_id)
  );
}
function validRevision(r: Revision) {
  return (
    validEvent(r) &&
    text(r.actor) && validButtons(r.buttons) && (r.op !== "delete" || !r.buttons?.length) &&
    (r.op === "delete" ? r.reply === "" && !r.enabled : validReply(r.reply)) &&
    typeof r.enabled === "boolean" &&
    ["save", "enable", "disable", "delete"].includes(r.op)
  );
}

export async function commands(
  target: Target,
  change: Change,
  before: Revision | undefined,
  signal: AbortSignal,
): Promise<View> {
  const v = await ftRequest<View>("commands", { ...target, ...change }, signal);
  if (
    v.project_id !== target.project_id ||
    v.resource_id !== target.resource_id ||
    v.binding_id !== target.binding_id ||
    !Array.isArray(v.commands) ||
    !Array.isArray(v.history) ||
    !Array.isArray(v.operations)
  )
    throw Error();
  const catalog = v.catalog;
  if (catalog !== undefined && (!catalog || !Array.isArray(catalog.items) || !Array.isArray(catalog.reports) ||
      catalog.items.some(i=>!i || typeof i.name!=="string" || !/^[a-z]+$/.test(i.name) ||
        !Number.isSafeInteger(i.version) || i.version<0 || typeof i.enabled!=="boolean" || typeof i.custom!=="boolean" ||
        (i.enabled && (i.version===0 || i.custom)) || (i.rules!==null && typeof i.rules!=="string") ||
        (i.last!==null && (!i.last || !time(i.last.at) || !["SUCCESS","PENDING","UNKNOWN"].includes(i.last.status)))) ||
      new Set(catalog.items.map(i=>i.name)).size!==catalog.items.length ||
      catalog.reports.some(r=>!Array.isArray(r)||r.length!==2||!time(r[0])||!positive(r[1])))) throw Error();
  const versions = new Map<string, Revision>();
  const latest = new Map<string, Revision>();
  for (const r of v.history) {
    if (!validRevision(r) || versions.has(r.operation_id)) throw Error();
    const prior = latest.get(r.name);
    if (
      r.version !== (prior?.version ?? 0) + 1 ||
      (r.op === "save"
        ? r.enabled !== (prior?.enabled ?? false)
        : r.op === "delete"
          ? !prior || prior.op === "delete"
          : !prior || prior.op === "delete" ||
          r.reply !== prior.reply || !sameButtons(r.buttons, prior.buttons) ||
          r.enabled === prior.enabled ||
          r.enabled !== (r.op === "enable"))
    )
      throw Error();
    versions.set(r.operation_id, r);
    latest.set(r.name, r);
  }
  const live = [...latest.values()].filter((r) => r.op !== "delete");
  if (
    v.commands.length !== live.length ||
    new Set(v.commands.map((r) => r.name)).size !== live.length
  )
    throw Error();
  for (const r of v.commands) {
    const last = latest.get(r.name);
    if (
      !validRevision(r) ||
      !last || last.op === "delete" || !sameButtons(last.buttons, r.buttons) ||
      (
        [
          "name",
          "reply",
          "enabled",
          "version",
          "actor",
          "at",
          "op",
          "operation_id",
        ] as const
      ).some((k) => last[k] !== r[k])
    )
      throw Error();
  }
  const seen = new Set<string>();
  for (const e of v.operations) {
    if (!validEvent(e) || seen.has(e.operation_id)) throw Error();
    seen.add(e.operation_id);
    const r = versions.get(e.op === "reply" ? e.revision_id : e.operation_id);
    if (!r || e.name !== r.name || e.version !== r.version) throw Error();
    if (e.op === "reply") {
      if (
        versions.has(e.operation_id) ||
        r.op === "delete" ||
        (e.status === "REFUSED_DISABLED"
          ? r.enabled || e.finished_at !== e.at
          : !r.enabled || !["SUCCESS", "PENDING", "UNKNOWN"].includes(e.status)) ||
        (e.status === "SUCCESS"
          ? !positive(e.message_id)
          : e.message_id !== null) ||
        (e.status === "PENDING"
          ? e.finished_at !== null
          : e.finished_at === null || !time(e.finished_at) || e.finished_at < e.at)
      )
        throw Error();
    } else if (
      e.status !== "SUCCESS" ||
      e.op !== r.op ||
      e.at !== r.at ||
      e.actor !== r.actor
    )
      throw Error();
  }
  if (v.history.some((r) => !seen.has(r.operation_id))) throw Error();
  if (change.op !== "list") {
    const saved = latest.get(change.name);
    if (
      !saved ||
      saved.op !== change.op ||
      saved.version !== change.expected_version + 1 ||
      saved.reply !== (change.op === "save" ? change.reply : change.op === "delete" ? "" : before?.reply) ||
      !sameButtons(saved.buttons, change.op === "save" ? change.buttons : change.op === "delete" ? [] : before?.buttons) ||
      saved.enabled !==
        (change.op === "save"
          ? (before?.enabled ?? false)
          : change.op === "enable") ||
      (before && versions.get(before.operation_id)?.name !== before.name)
    )
      throw Error();
    // A mutation response alone does not establish durable state.
    if (signal.aborted) throw Error();
    const read = await commands(target, { op: "list" }, undefined, signal);
    const confirmed = [...read.history].reverse().find((r) => r.name === change.name);
    if (!confirmed || confirmed.operation_id !== saved.operation_id ||
        confirmed.version !== saved.version || confirmed.actor !== saved.actor ||
        confirmed.op !== saved.op || confirmed.reply !== saved.reply ||
        !sameButtons(confirmed.buttons, saved.buttons) || confirmed.enabled !== saved.enabled || confirmed.at !== saved.at)
      throw Error();
    return read;
  }
  return v;
}

// Only the server can resolve the project session, live credentials and rule
// selectors. Never send a worker cookie or call the internal worker endpoint.
export async function pollGroup(target: Target) {
  const result = await ftRequest<{ status: string }>("commands", {
    op: "poll_membership_event",
    ...target,
  });
  switch (result.status) {
    case "NO_PROVIDER_UPDATE":
    case "MEMBERSHIP_OBSERVED":
    case "FT_COMMAND_IGNORED":
    case "FT_COMMAND_DISABLED":
    case "FT_COMMAND_SENT":
    case "FT_COMMAND_UNKNOWN":
    case "FT_NOTICE_SENT":
    case "FT_NOTICE_UNKNOWN":
    case "POLICY_EVALUATED":
    case "EVALUATION_REPLAY":
      return result.status;
    default:
      throw Error();
  }
}

export function noticeMessage(status: "FT_NOTICE_SENT" | "FT_NOTICE_UNKNOWN", ru: boolean) {
  if (status === "FT_NOTICE_SENT")
    return ru
      ? "Одна инструкция отправлена. Неизвестно, прочитал ли её участник."
      : "One instruction message was sent. It is unknown whether the member read it.";
  return ru
    ? "Отправка инструкции не подтверждена. Автоматического повтора не будет."
    : "Sending the instruction message could not be confirmed. It will not be retried automatically.";
}

export type CatalogItem = {
  name: string; version: number; enabled: boolean; custom: boolean; rules: string | null;
  last: { status: "PENDING" | "UNKNOWN" | "SUCCESS"; at: number } | null;
};
export type CatalogChange = { op: "toggle"; item: CatalogItem; text?: string };

export async function toggleBuiltin(target: Target, {item, text}: CatalogChange, signal: AbortSignal) {
  const enabled = !item.enabled;
  const saved = await ftRequest<View>("commands", {
    ...target, op: enabled ? "enable" : "disable", name: "builtin:" + item.name,
    expected_version: item.version, ...(text !== undefined ? {reply: text} : {}),
  }, signal);
  const confirmed = (v: View) => v.project_id === target.project_id && v.binding_id === target.binding_id &&
    v.resource_id === target.resource_id && v.catalog?.items.some(x => x.name === item.name && !x.custom &&
      x.version === item.version + 1 && x.enabled === enabled && (text === undefined || x.rules === text));
  if (!confirmed(saved) || signal.aborted) throw Error();
  const read = await commands(target, {op:"list"}, undefined, signal);
  if (!confirmed(read)) throw Error();
  return read;
}
