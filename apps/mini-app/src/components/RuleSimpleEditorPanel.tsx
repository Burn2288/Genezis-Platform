import { useState } from "react";
import type { RulePredicate, RuleSpec } from "../api/ruleEditor";
import { StatusBadge } from "./StatusBadge";

export interface RuleSimpleEditorPanelProps {
  locale: "ru" | "en";
  step?: number;
  draftSpec: RuleSpec;
  canDraft: boolean;
  busy: boolean;
  isComplexPredicate: boolean;
  onChangeSpec: (next: RuleSpec) => void;
}

type SimpleActionType = "warn" | "review" | "restrict";
type SimpleTrigger = "MESSAGE" | "JOIN_OBSERVED" | "MODERATION_FACT";

const TRIGGERS: readonly SimpleTrigger[] = [
  "MESSAGE",
  "JOIN_OBSERVED",
  "MODERATION_FACT",
];

const SIMPLE_ACTIONS: readonly SimpleActionType[] = ["warn", "review", "restrict"];

interface SimpleEditorCopy {
  readonly heading: string;
  readonly subtitle: string;
  readonly readOnlyNotice: string;
  readonly complexPreservedTitle: string;
  readonly complexPreservedBody: string;
  readonly ruleIdLabel: string;
  readonly triggerLabel: string;
  readonly enabledLabel: string;
  readonly priorityLabel: string;
  readonly predicateHeading: string;
  readonly opLabel: string;
  readonly fieldLabel: string;
  readonly valueLabel: string;
  readonly actionHeading: string;
  readonly actionTypeLabel: string;
  readonly restrictSecondsLabel: string;
  readonly triggerMessage: string;
  readonly triggerJoin: string;
  readonly triggerFact: string;
  readonly actionWarn: string;
  readonly actionReview: string;
  readonly actionRestrict: string;
}

const COPY: Record<"ru" | "en", SimpleEditorCopy> = {
  ru: {
    heading: "Конструктор правила",
    subtitle:
      "Выберите шаблон или настройте правило вручную.",
    readOnlyNotice:
      "Вы можете просматривать правило. Для изменения и сохранения черновика нужны права редактора.",
    complexPreservedTitle: "Сложное условие сохранено без изменений",
    complexPreservedBody:
      "Здесь есть вложенные группы, неподдерживаемое условие или несколько действий. Простой режим не перезаписывает их — редактируйте выражение в расширенном JSON-режиме.",
    ruleIdLabel: "Код правила",
    triggerLabel: "Событие",
    enabledLabel: "Правило активно",
    priorityLabel: "Приоритет (0–1000)",
    predicateHeading: "Условие",
    opLabel: "Как сравнивать",
    fieldLabel: "Что проверять",
    valueLabel: "Значение",
    actionHeading: "Действие",
    actionTypeLabel: "Что сделать",
    restrictSecondsLabel: "Срок (сек.)",
    triggerMessage: "Сообщение",
    triggerJoin: "Вступление участника",
    triggerFact: "Событие модерации",
    actionWarn: "Предупредить участника",
    actionReview: "Передать на проверку",
    actionRestrict: "Запретить писать на время",
  },
  en: {
    heading: "Simple Rule Builder",
    subtitle:
      "Choose a template or set the event, conditions and action. Both modes edit the same draft.",
    readOnlyNotice:
      "You can view this rule. You need permission to edit and save drafts.",
    complexPreservedTitle: "Complex conditions kept unchanged",
    complexPreservedBody:
      "This rule uses nested groups, an unsupported condition or multiple actions. Simple mode keeps them read-only — edit the expression in Advanced JSON mode.",
    ruleIdLabel: "Rule ID",
    triggerLabel: "When to check the rule",
    enabledLabel: "Rule is active",
    priorityLabel: "Priority (0–1000)",
    predicateHeading: "Conditions",
    opLabel: "How to compare",
    fieldLabel: "What to check",
    valueLabel: "Comparison value",
    actionHeading: "Rule Action",
    actionTypeLabel: "What to do",
    restrictSecondsLabel: "Restriction duration (seconds)",
    triggerMessage: "Message",
    triggerJoin: "Member joined",
    triggerFact: "Moderation event",
    actionWarn: "Warn the member",
    actionReview: "Queue for review",
    actionRestrict: "Temporary restriction",
  },
};

function triggerLabel(trigger: SimpleTrigger, copy: SimpleEditorCopy): string {
  switch (trigger) {
    case "MESSAGE":
      return copy.triggerMessage;
    case "JOIN_OBSERVED":
      return copy.triggerJoin;
    case "MODERATION_FACT":
      return copy.triggerFact;
  }
}

function actionLabel(action: SimpleActionType, copy: SimpleEditorCopy): string {
  switch (action) {
    case "warn":
      return copy.actionWarn;
    case "review":
      return copy.actionReview;
    case "restrict":
      return copy.actionRestrict;
  }
}

function parseSimpleAction(raw: unknown): SimpleActionType {
  if (raw === "warn" || raw === "review" || raw === "restrict") {
    return raw;
  }
  return "warn";
}

const labels = {
  "event.type": ["Тип события", "Event type"],
  "event.text": ["Текст сообщения", "Message text"],
  "event.contentType": ["Тип содержимого", "Content type"],
  "subject.isNewcomer": ["Новый участник", "New member"],
  "fact.kind": ["Тип события модерации", "Moderation event type"],
  "fact.count": ["Количество", "Count"],
  "fact.notificationEligible": ["Разрешено уведомление", "Notification eligible"],
} as const;
type Field = keyof typeof labels;
const opLabels = {
  in: ["Одно из значений", "One of"],
  regex: ["Регулярное выражение", "Regular expression"],
  eq: ["Равно", "Equals"], contains: ["Содержит", "Contains"],
  gt: ["Больше", "Greater than"], gte: ["Не меньше", "At least"],
  lt: ["Меньше", "Less than"], lte: ["Не больше", "At most"],
} as const;
function fieldsFor(trigger: string) {
  return (Object.keys(labels) as Field[]).filter((field) =>
    field.startsWith("fact.") ? trigger === "MODERATION_FACT" :
      field === "event.type" || field === "subject.isNewcomer" || trigger === "MESSAGE");
}
function operators(field: Field): (keyof typeof opLabels)[] {
  if (field === "fact.count") return ["eq", "gt", "gte", "lt", "lte"];
  if (field === "subject.isNewcomer" || field === "fact.notificationEligible") return ["eq"];
  return field === "event.text" ? ["eq", "contains", "in", "regex"] : ["eq", "contains", "in"];
}
function initial(field: Field, trigger: string): RulePredicate {
  const value = field === "fact.count" ? 0 : operators(field).length === 1 ? true :
    field === "event.type" ? trigger : "";
  return { op: "eq", field, value };
}

export function validPriority(value: unknown): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= 0 && value <= 1000;
}

// Global exclusions must stay outside the match group, especially for ANY.
function splitPredicate(root: RulePredicate) {
  const args = root.args;
  if (root.op === "all" && Array.isArray(args) && args.length > 1 &&
      Object.keys(root).every(k => k === "op" || k === "args") &&
      (args[0]?.op === "all" || args[0]?.op === "any") &&
      args.slice(1).every(row => row?.op === "not")) {
    return { match: args[0], exclusions: args.slice(1) };
  }
  return { match: root, exclusions: [] };
}

export function simpleConditions(spec: RuleSpec): RulePredicate[] | null {
  const { match: root, exclusions } = splitPredicate(spec.predicate);
  const grouped = root.op === "all" || root.op === "any";
  const rows = grouped ? root.args : [root];
  if (!TRIGGERS.some((t) => t === spec.trigger) || !Array.isArray(rows) || !rows.length ||
      (grouped && Object.keys(root).some((k) => k !== "op" && k !== "args"))) return null;
  for (const row of [...rows, ...exclusions]) {
    if (!row || (row.op === "not" && Object.keys(row).some((k) => k !== "op" && k !== "arg"))) return null;
    const leaf = row.op === "not" ? row.arg : row;
    const field = leaf?.field as Field;
    if (!leaf || !fieldsFor(spec.trigger).includes(field) ||
        !operators(field).some((op) => op === leaf.op) ||
        Object.keys(leaf).some((k) => !["op", "field", "value"].includes(k)) ||
        (leaf.op === "in"
          ? !Array.isArray(leaf.value) || leaf.value.some(v => typeof v !== "string" || /[\r\n]/.test(v))
          : typeof leaf.value !== typeof initial(field, spec.trigger).value)) return null;
  }
  return [...rows, ...exclusions];
}

export function invalidSimpleText(spec: RuleSpec): boolean {
  return simpleConditions(spec)?.some((row) => {
    const leaf = row.op === "not" ? row.arg : row;
    const value = leaf?.value;
    if (Array.isArray(value)) return !value.length || value.length > 32 || new Set(value).size !== value.length ||
      value.some(v => !v.trim() || Array.from(v).length > 128);
    return typeof value === "string" && (!value.length || Array.from(value).length > 256 ||
      (leaf?.op === "regex" && new TextEncoder().encode(value).length > 256) ||
      (leaf?.field === "event.text" && leaf.op !== "eq" && !value.trim()));
  }) ?? false;
}

function phrase(value = ""): RulePredicate {
  return { op: "contains", field: "event.text", value };
}

function template(key: string, burstMinimum: number): Pick<RuleSpec, "trigger" | "predicate" | "actions"> {
  if (key === "joinWarn") return {
    trigger: "MODERATION_FACT",
    predicate: { op: "eq", field: "fact.kind", value: "TELEGRAM_MEMBERSHIP_PRESENT" },
    actions: [{ type: "warn" }],
  };
  if (key === "spam" || key === "language" || key === "expression") return {
    trigger: "MESSAGE",
    predicate: key === "spam"
      ? { op: "any", args: [phrase("http://"), phrase("https://"), phrase("t.me/")] }
      : key === "expression" ? { op: "regex", field: "event.text", value: "" } : phrase(),
    actions: [{ type: "review" }],
  };
  if (key === "newcomer") return {
    trigger: "JOIN_OBSERVED",
    predicate: { op: "eq", field: "subject.isNewcomer", value: true },
    actions: [{ type: "review" }],
  };
  if (key === "join") return {
    trigger: "JOIN_OBSERVED", predicate: initial("event.type", "JOIN_OBSERVED"),
    actions: [{ type: "review" }],
  };
  if (key === "link") return {
    trigger: "MESSAGE", predicate: { op: "contains", field: "event.text", value: "https://" },
    actions: [{ type: "review" }],
  };
  const args: RulePredicate[] = [
    { op: "eq", field: "fact.kind", value: key === "burst" ? "GROUP_MESSAGE_BURST" : "FLOOD_THRESHOLD_EXCEEDED" },
    key === "burst" ? { op: "gte", field: "fact.count", value: burstMinimum }
      : { op: "gt", field: "fact.count", value: 5 },
  ];
  if (key === "warn") args.push({ op: "eq", field: "fact.notificationEligible", value: true });
  return { trigger: "MODERATION_FACT", predicate: { op: "all", args },
    actions: [{ type: key === "warn" ? "warn" : "review" }] };
}

export function RuleSimpleEditorPanel({
  locale,
  draftSpec,
  canDraft,
  busy, step,
  isComplexPredicate,
  onChangeSpec,
}: RuleSimpleEditorPanelProps) {
  const copy = COPY[locale];

  const generatedId = /^rule-[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/i.test(draftSpec.ruleId);
  const [showCode, setShowCode] = useState(false);
  const [preset, choose] = useState("");
  const [burstMinimum, setBurstMinimum] = useState(8);
  const ru = locale === "ru";
  const language = ru ? 0 : 1;
  const rows = simpleConditions(draftSpec) ?? [];
  const { match, exclusions } = splitPredicate(draftSpec.predicate);
  const count = rows.length - exclusions.length;
  const mode = match.op === "any" ? "any" : "all";
  const nodes = rows.reduce((n, row) => n + (row.op === "not" ? 2 : 1), exclusions.length ? 2 : 1);
  const textFilter = count > 0 && (count === 1 || mode === "any") &&
    rows.slice(0, count).every(row => row.field === "event.text" &&
      (row.op === "contains" || row.op === "regex"));
  const firstActionRaw = (draftSpec.actions[0] ?? { type: "warn" }) as unknown as Record<
    string,
    unknown
  >;
  const currentActionType = parseSimpleAction(firstActionRaw.type);
  const groupBurst = draftSpec.trigger === "MODERATION_FACT" && rows.some(row =>
    row.field === "fact.kind" && row.op === "eq" && row.value === "GROUP_MESSAGE_BURST");
  const flood = draftSpec.trigger === "MODERATION_FACT" && rows.some(row =>
    row.field === "fact.kind" && row.op === "eq" && row.value === "FLOOD_THRESHOLD_EXCEEDED");
  const threshold = rows.find(row => row.field === "fact.count" && (row.op === "gt" || row.op === "gte"));
  const minimum = mode === "all" && typeof threshold?.value === "number"
    ? Math.max(6, threshold.value + (threshold.op === "gt" ? 1 : 0)) : null;
  const newcomer = rows.some(row => row.field === "subject.isNewcomer" && row.value === true);
  const seconds = firstActionRaw.durationSeconds;
  const validDuration = typeof seconds === "number" && Number.isInteger(seconds) && seconds >= 1 && seconds <= 2592000;

  const disabled = !canDraft || busy;
  const predicateDisabled = disabled || isComplexPredicate;
  const replaceRows = (next: RulePredicate[], join = mode, excluded = exclusions.length) => {
    if (predicateDisabled || !next.length) return;
    const args = next.slice(0, next.length - excluded);
    if (!args.length) return;
    const group = { op: join, args };
    const predicate = excluded ? { op: "all", args: [group, ...next.slice(args.length)] }
      : args.length === 1 ? args[0] : group;
    onChangeSpec({ ...draftSpec, predicate });
  };

  const updateAction = (nextType: SimpleActionType, nextDurationSecs?: number) => {
    if (isComplexPredicate) {
      return;
    }
    const nextAction =
      nextType === "restrict"
        ? { type: "restrict", durationSeconds: nextDurationSecs, dimension: "sendMessages" }
        : { type: nextType };
    onChangeSpec({
      ...draftSpec,
      actions: [nextAction],
    });
  };

  // Compact only literal alternatives. Each value remains a separate contains node.
  const compact = mode === "any" && count > 1 && rows.slice(0, count).every(row =>
    row.field === "event.text" && row.op === "contains" && typeof row.value === "string" && !/[\r\n]/.test(row.value));
  const [individual, expand] = useState(false);
  const renderRow = (row: RulePredicate, index: number) => {
            const excluded = index >= count;
            const negated = row.op === "not";
            const leaf = negated ? row.arg! : row;
            const field = leaf.field as Field;
            const ops = operators(field);
            // Only exact matches use named choices. Literal text and lists keep their original values.
            const namedValues = field === "event.type"
              ? TRIGGERS.map(value => [value, triggerLabel(value, copy)] as const)
              : field === "fact.kind" ? [
                ["TELEGRAM_MEMBERSHIP_PRESENT", ru ? "Участник в группе" : "Member present"],
                ["GROUP_MESSAGE_BURST", ru ? "Всплеск сообщений в группе" : "Group message burst"],
                ["FLOOD_THRESHOLD_EXCEEDED", ru ? "Флуд одного автора" : "Flood from one sender"],
              ] : [];
            const namedMatch = leaf.op === "eq" && namedValues.some(([value]) => value === leaf.value);
            const edit = (next: RulePredicate, invert = negated) =>
              replaceRows(rows.map((r, i) => i === index ? (invert ? { op: "not", arg: next } : next) : r));
            const suffix = index ? "-" + index : "";
            return <fieldset key={index} className="stack-xs" disabled={disabled} style={{ minWidth: 0 }}>
              <legend>{excluded ? (ru ? "Исключение" : "Exception") : (ru ? "Условие" : "Condition")} {index + 1 - (excluded ? count : 0)}</legend>
              <label className="field-group stack-xs">{copy.fieldLabel}
                <select className="select" data-testid={"simple-predicate-field-select" + suffix}
                  value={field} onChange={(e) => edit(initial(e.target.value as Field, draftSpec.trigger))}>
                  {fieldsFor(draftSpec.trigger).map((f) =>
                    <option key={f} value={f}>{labels[f][language]}</option>)}
                </select>
              </label>
              <label className="field-group stack-xs">{copy.opLabel}
                <select className="select" data-testid={"simple-predicate-op-select" + suffix}
                  value={leaf.op} onChange={(e) => {
                    const op = e.target.value;
                    const value = op === "in" ? [String(leaf.value)] :
                      Array.isArray(leaf.value) ? leaf.value[0] ?? "" : leaf.value;
                    edit({ ...leaf, op, value });
                  }}>
                  {ops.map((op) => <option key={op} value={op}>{opLabels[op][language]}</option>)}
                </select>
              </label>
              <label className="field-group stack-xs">{copy.valueLabel}
                {namedMatch ? <select className="select" data-testid={"simple-predicate-value-input" + suffix}
                  value={String(leaf.value)} onChange={e => edit({ ...leaf, value: e.target.value })}>
                  {namedValues.map(([value, label]) => <option key={value} value={value}>{label}</option>)}
                  <option value="">{ru ? "Ввести другое значение" : "Enter another value"}</option>
                </select> : Array.isArray(leaf.value) ? <>
                  <textarea className="input" rows={4} data-testid={"condition-list" + suffix}
                    value={leaf.value.join("\n")} onChange={e => edit({ ...leaf, value: e.target.value.split("\n") })} />
                  <small>{ru ? "Точное совпадение с учётом регистра. По одному значению в строке, до 32 разных строк по 128 символов. Пробелы сохраняются."
                    : "Exact, case-sensitive match. Up to 32 unique lines of 128 characters each. Spaces are preserved."}</small>
                </> : typeof leaf.value === "string" ? <input className="input"
                  data-testid={"simple-predicate-value-input" + suffix} value={leaf.value}
                  onChange={(e) => edit({ ...leaf, value: e.target.value })} /> :
                  <select className="select" data-testid={"simple-predicate-value-input" + suffix}
                    value={String(leaf.value)} onChange={(e) => edit({ ...leaf,
                      value: field === "fact.count" ? Number(e.target.value) : e.target.value === "true" })}>
                    {field === "fact.count" ? Array.from({ length: 129 }, (_, n) =>
                      <option key={n} value={n}>{n}</option>) : <>
                      <option value="true">{ru ? "Да" : "Yes"}</option>
                      <option value="false">{ru ? "Нет" : "No"}</option>
                    </>}
                  </select>}
              </label>
              {leaf.op === "regex" && <small data-testid={"regex-help" + suffix}>
                {ru ? "До 256 байт UTF-8. Поддерживаются ^, $, точка, классы и квантификаторы ?, *, +. Без групп и |. Синтаксис проверит сервер при сохранении."
                  : "Up to 256 UTF-8 bytes. Supports ^, $, dot, classes and ?, *, +. No groups or |. The server checks syntax on save."}
                {" · "}{new TextEncoder().encode(String(leaf.value)).length}/256
              </small>}
              {!excluded && <label><input type="checkbox" checked={negated} disabled={!negated && nodes >= 128}
                onChange={() => edit(leaf, !negated)} /> {ru ? "Условие не должно выполняться" : "Condition must not match"}</label>}
              {(excluded || count > 1) && <button className="btn" type="button"
                onClick={() => replaceRows(rows.filter((_, i) => i !== index), mode, exclusions.length - Number(excluded))}>
                {excluded ? (ru ? "Удалить исключение" : "Remove exception") : (ru ? "Удалить условие" : "Remove condition")}
              </button>}
            </fieldset>;
  };
  return (
    <section
      className="card rules-card stack-sm"
      data-testid="rule-simple-editor-panel"
      aria-label={copy.heading}
      style={{
        minWidth: 0,
        maxWidth: "100%",
        boxSizing: "border-box",
        overflowWrap: "anywhere",
      }}
    >
      {step === undefined && <>
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <h2 style={{ margin: 0, fontSize: "1.0625rem" }}>{copy.heading}</h2>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {copy.subtitle}
        </p>
      </div>
      </>}
      {!canDraft && (
        <p className="text-xs text-muted" style={{ margin: 0 }}>
          {copy.readOnlyNotice}
        </p>
      )}

      {isComplexPredicate && (
        <div
          className="card-subtle state-panel--warn stack-xs text-xs"
          data-testid="simple-complex-preserved-banner"
          role="status"
          style={{
            minWidth: 0,
            maxWidth: "100%",
            boxSizing: "border-box",
            overflowWrap: "anywhere",
          }}
        >
          <StatusBadge tone="warn" icon="!" label={copy.complexPreservedTitle} />
          <p style={{ margin: 0 }}>{copy.complexPreservedBody}</p>
        </div>
      )}

      <div hidden={step !== undefined && step !== 1} className="stack-sm">
      <label className="field-group stack-xs" htmlFor="simple-trigger-field">
        <span className="text-xs" style={{ fontWeight: 600 }}>
          {copy.triggerLabel}
        </span>
        <select
          id="simple-trigger-field"
          className="select"
          data-testid="simple-trigger-select"
          value={draftSpec.trigger}
          onChange={(ev) => {
            const trigger = ev.target.value as SimpleTrigger;
            if (!window.confirm(ru ? "Сменить событие? Условия и исключения будут сброшены." : "Change event and reset conditions and exceptions?")) return;
            onChangeSpec({
              ...draftSpec,
              trigger,
              predicate: { op: "eq", field: "event.type", value: trigger },
            });
          }}
          disabled={predicateDisabled}
          style={{
            width: "100%",
            maxWidth: "100%",
            minWidth: 0,
            minHeight: "44px",
            boxSizing: "border-box",
          }}
        >
          {TRIGGERS.map((t) => (
            <option key={t} value={t}>
              {triggerLabel(t, copy)}
            </option>
          ))}
        </select>
        <small>{locale === "ru"
          ? "При смене события условие сбросится."
          : "Changing the event resets the condition to match the selected event type."}</small>
      </label>
      {!isComplexPredicate && (
        <div className="card-subtle stack-xs">
          <label className="field-group stack-xs">
            {ru ? "Шаблон правила" : "Rule template"}
            <select className="select" value={preset} disabled={disabled}
              data-testid="simple-template" onChange={(e) => choose(e.target.value)}>
              <option value="">{ru ? "Выберите шаблон" : "Choose a template"}</option>
              <option value="spam">{ru ? "Проверка ссылок" : "Anti-spam — review links"}</option>
              <option value="language">{ru ? "Антимат — свой список" : "Profanity filter — custom phrases"}</option>
              <option value="expression">{ru ? "Проверка выражений" : "Expression filter — review"}</option>
              <option value="link">{ru ? "Проверка HTTPS-ссылок" : "HTTPS link — review"}</option>
              <option value="newcomer">{ru ? "Проверка новичков" : "Newcomer protection — review join"}</option>
              <option value="join">{ru ? "Всплеск входов — проверить всех" : "Join surge — review each join"}</option>
              <option value="joinWarn">{ru ? "Предупредить при входе" : "Warn on join"}</option>
              <option value="burst">{ru ? "Всплеск сообщений в группе" : "Group message burst"}</option>
              <option value="flood">{ru ? "Антифлуд — на проверку" : "Flood — review"}</option>
              <option value="warn">{ru ? "Антифлуд — предупредить при разрешении" : "Flood — warn when eligible"}</option>
            </select>
          </label>
          {preset === "burst" && <label className="field-group stack-xs">
            {ru ? "Минимум сообщений всей группы за 10 секунд" : "Minimum messages across the group in 10 seconds"}
            <select className="select" disabled={disabled} data-testid="burst-minimum" value={burstMinimum}
              onChange={e => setBurstMinimum(Number(e.target.value))}>
              {Array.from({ length: 123 }, (_, i) => <option key={i} value={i + 6}>{i + 6}</option>)}
            </select>
          </label>}
          {(preset === "burst" || preset === "join") && <small data-testid="surge-scope">
            {preset === "burst"
              ? (ru ? "Все авторы выбранной группы за 10 секунд. Повторы и правки не учитываются."
                : "All senders in the selected group over 10 seconds. Duplicates and edits are excluded.")
              : (ru ? "Вступления проверяются по отдельности." : "Each join is checked separately.")}
          </small>}
          {preset && <>
            <small>{ru ? "Шаблон заменит событие, условия и действие в черновике. Сохранение отдельно."
              : "This replaces the event, conditions and action in the draft. Save separately."}</small>
            <button type="button" disabled={disabled} className="btn" data-testid="apply-template"
              onClick={() => {
                if (!window.confirm(ru ? "Заменить событие, условия, исключения и действие настройками шаблона?" : "Replace event, conditions, exceptions and action with this template?")) return;
                expand(false);
                onChangeSpec({ ...draftSpec, ...template(preset, burstMinimum) }); choose(""); }}>
              {ru ? "Применить шаблон" : "Apply template"}
            </button>
          </>}
        </div>
      )}
      </div>
      <div hidden={step !== undefined && step !== 2} className="stack-sm">
      {groupBurst && <div className="card-subtle stack-xs" data-testid="group-burst-scope">
        <strong>{ru ? "Всплеск всей группы · 10 секунд" : "Group burst · 10 seconds"}</strong>
        <p>{ru ? "Все авторы вместе. При достижении порога создаётся проверка группы без санкций участникам."
          : "All senders combined. Reaching the threshold creates a group review without member sanctions."}</p>
        <p>{ru ? "Оставьте оба условия шаблона и действие «Передать на проверку». Минимум сообщений "
          : "Keep both template conditions and the review action. Minimum messages "}{minimum ?? "—"}</p>
      </div>}
      {!isComplexPredicate && flood && <div className="card-subtle stack-xs" data-testid="flood-scope">
        <strong>{ru ? "Антифлуд · один автор в этой группе" : "Flood control · one sender in this group"}</strong>
        <p>{ru ? "Проверка начинается с шестого нового сообщения одного автора за 10 секунд. Дополнительные условия уточняют, когда сработает правило."
          : "Checks start when one sender posts six messages in ten seconds. Additional conditions determine when the rule applies."}</p>
        {minimum !== null && <p>{minimum > 128
          ? (ru ? "Порог недостижим. Максимум счётчика — 128." : "Threshold unreachable. The counter stops at 128.")
          : (ru ? "Для этих условий нужно сообщений не меньше " : "Minimum messages required by these conditions: ") + minimum}</p>}
        {mode === "any" && <p>{ru ? "Любое условие может сработать отдельно, даже если сообщений мало."
          : "Any condition can match on its own, even if there are few messages."}</p>}
      </div>}
      {!isComplexPredicate && (newcomer || draftSpec.trigger === "JOIN_OBSERVED") &&
        <small data-testid="join-scope">{newcomer
          ? (ru ? "Признак новичка задаёт сервер. При неизвестной истории это условие не совпадёт."
            : "The server supplies newcomer status. Unknown history does not match this condition.")
          : (ru ? "Каждое наблюдаемое вступление проверяется отдельно. Частота входов группы не вычисляется."
            : "Each observed join is checked separately. Group join frequency is unavailable.")}</small>}
      {/* Simple Predicate Controls */}
      <div
        className="card-subtle rules-card stack-xs"
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <strong className="text-sm">{copy.predicateHeading}</strong>

        {isComplexPredicate ? (
          <details>
            <summary>{ru ? "Подробности условия" : "Condition details"}</summary>
            <pre style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>{JSON.stringify(draftSpec.predicate, null, 2)}</pre>
          </details>
        ) : <>
          {textFilter && (!compact || individual) && <p className="text-xs">{ru
            ? "Совпадение с любым условием учитывает регистр. «Содержит» ищет и внутри слова. Добавьте свои варианты написания и исключения. Встроенного словаря нет."
            : "Matches any condition, case-sensitive. Contains also matches inside words. Supply your own spellings and exceptions. No built-in dictionary."}</p>}
          {count > 1 && <label className="field-group stack-xs">
            {ru ? "Когда срабатывает правило" : "Match mode"}
            <select className="select" data-testid="condition-mode" value={mode} disabled={disabled}
              onChange={(e) => replaceRows(rows, e.target.value as "all" | "any")}>
              <option value="all">{ru ? "Все условия" : "All conditions"}</option>
              <option value="any">{ru ? "Любое условие" : "Any condition"}</option>
            </select>
          </label>}
          {compact && !individual ? <>
            <label className="stack-xs">{ru ? "Текст содержит любое из значений" : "Text contains any of"}
              <textarea className="input" rows={Math.min(10, count + 1)} data-testid="rule-alternatives"
                disabled={disabled} value={rows.slice(0, count).map(row => row.value).join("\n")}
                onChange={e => {
                  const values = e.target.value.split("\n");
                  if (nodes - count + values.length <= 128) replaceRows([...values.map(phrase), ...exclusions], "any");
                }} />
            </label>
            <small>{ru ? "Одно значение в строке. Регистр важен." : "One value per line. Case sensitive."}</small>
            <button className="r4-secondary btn btn-secondary" type="button" onClick={() => expand(true)}>{ru ? "Настроить по отдельности" : "Edit separately"}</button>
          </> : rows.slice(0, count).map(renderRow)}
          {invalidSimpleText(draftSpec) && <p role="alert">
            {ru ? "Проверьте текстовые условия (до 256 символов) и списки (1–32 строки до 128 символов без повторов и пустых строк). Для регулярного выражения предел 256 байт UTF-8."
              : "Check text conditions (up to 256 characters) and lists (1–32 distinct nonblank lines of up to 128 characters). Regular expressions allow 256 UTF-8 bytes."}
          </p>}
          {textFilter && <div className="row-wrap">
            <button type="button" className="btn" data-testid="add-phrase" disabled={disabled || nodes >= 128}
              onClick={() => replaceRows([...rows.slice(0, count), phrase(), ...exclusions], "any")}>
              {ru ? "Добавить слово или фразу" : "Add word or phrase"}
            </button>
          </div>}
          <button className="btn" type="button" disabled={disabled || nodes >= 128}
            data-testid="add-condition" onClick={() => replaceRows([...rows.slice(0, count), initial("event.type", ""), ...exclusions])}>
            {ru ? "Добавить условие" : "Add condition"}
          </button>
          <details className="stack-xs"><summary>{ru ? "Дополнительно · Исключения" : "Advanced · Exceptions"} ({exclusions.length})</summary>
            {exclusions.map((row, index) => renderRow(row, count + index))}
            {textFilter && <>
            <button type="button" className="btn" data-testid="exclude-phrase"
              disabled={disabled || nodes + (exclusions.length ? 2 : 3) > 128}
              onClick={() => replaceRows([...rows, { op: "not", arg: phrase() }], mode, exclusions.length + 1)}>
              {ru ? "Исключить сообщения с фразой" : "Exclude messages containing a phrase"}
            </button>
            </>}
          <p className="text-xs">{ru ? "При совпадении с любым исключением правило не сработает."
            : "Any matching exception prevents this rule from matching."}</p>
          <button type="button" className="btn" data-testid="add-exception"
            disabled={disabled || nodes + (exclusions.length ? 2 : 3) > 128}
            onClick={() => replaceRows([...rows, { op: "not", arg: initial("event.type", "") }],
              mode, exclusions.length + 1)}>
            {ru ? "Добавить исключение" : "Add exception"}
          </button>
          </details>
        </>}
      </div>
      </div>
      <div hidden={step !== undefined && step !== 3} className="stack-sm">
      {/* Action Controls */}
      {isComplexPredicate ? <details>
        <summary>{ru ? "Подробности действий" : "Action details"}</summary>
        <pre style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>{JSON.stringify(draftSpec.actions, null, 2)}</pre>
      </details> : <div
        className="card-subtle rules-card stack-xs"
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <strong className="text-sm">{copy.actionHeading}</strong>

        <label className="field-group stack-xs" htmlFor="simple-action-type-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.actionTypeLabel}
          </span>
          <select
            id="simple-action-type-field"
            className="select"
            data-testid="simple-action-type-select"
            value={currentActionType}
            onChange={(ev) =>
              updateAction(ev.target.value as SimpleActionType)
            }
            disabled={predicateDisabled}
            style={{
              width: "100%",
              maxWidth: "100%",
              minWidth: 0,
              minHeight: "44px",
              boxSizing: "border-box",
            }}
          >
            {SIMPLE_ACTIONS.map((a) => (
              <option key={a} value={a}>
                {actionLabel(a, copy)}
              </option>
            ))}
          </select>
        </label>

        <p data-testid="reaction-scope">{currentActionType === "restrict"
          ? (ru ? "Срок относится к запрету отправки сообщений. У самого правила нет даты окончания."
            : "Duration applies to the sending restriction. The rule itself has no expiry date.")
          : currentActionType === "review"
            ? (ru ? "Передать на проверку без автоматического ограничения." : "Queue for review without an automatic restriction.")
            : draftSpec.trigger === "MODERATION_FACT" && rows.some(row =>
                row.field === "fact.kind" && row.op === "eq" && row.value === "TELEGRAM_MEMBERSHIP_PRESENT")
              ? (ru
                ? "До вступления участник отправляет /warn_once в личку боту группы. Разрешение действует 5 минут. Не больше одного предупреждения в сутки."
                : "Before joining, the member sends /warn_once privately to the group bot. Permission lasts 5 minutes. At most one warning per 24 hours.")
              : (ru ? "Для этого события отправка личного предупреждения не предусмотрена."
                : "Private warnings are unavailable for this event.")}</p>
        {currentActionType === "restrict" && <>
          <div style={{ display: "flex", flexWrap: "wrap", gap: 8 }}>
            {([ [600, "10 мин", "10 min"], [3600, "1 час", "1 hour"], [86400, "1 день", "1 day"] ] as const)
              .map(([duration, labelRu, labelEn]) => <button key={duration} type="button" className="btn"
                data-testid={"restrict-" + duration} disabled={predicateDisabled} aria-pressed={seconds === duration}
                onClick={() => updateAction("restrict", duration)}>{ru ? labelRu : labelEn}</button>)}
          </div>
          <label className="field-group stack-xs" htmlFor="simple-restrict-seconds-field">
            <span className="text-xs" style={{ fontWeight: 600 }}>
              {copy.restrictSecondsLabel}
            </span>
            <input
              id="simple-restrict-seconds-field"
              type="number"
              min={1}
              max={2592000}
              className="input"
              data-testid="simple-restrict-seconds-input"
              step={1}
              required
              aria-invalid={!validDuration}
              value={typeof seconds === "number" ? seconds : ""}
              onChange={(ev) =>
                updateAction("restrict", ev.target.value === "" ? undefined : ev.target.valueAsNumber)
              }
              disabled={predicateDisabled}
              style={{
                width: "100%",
                maxWidth: "100%",
                minWidth: 0,
                minHeight: "44px",
                boxSizing: "border-box",
              }}
            />
          </label>
          {!validDuration && <small role="alert">{ru
            ? "Укажите целое число секунд от 1 до 2 592 000 (30 дней)."
            : "Enter whole seconds from 1 to 2,592,000 (30 days)."}</small>}
        </>}
      </div>}
      <div
        style={{
          display: "flex",
          flexWrap: "wrap",
          alignItems: "center",
          gap: "12px",
          minWidth: 0,
        }}
      >
        <label
          className="touch-target"
          style={{
            display: "flex",
            alignItems: "center",
            gap: "8px",
            minHeight: "44px",
            cursor: disabled ? "not-allowed" : "pointer",
          }}
        >
          <input
            type="checkbox"
            data-testid="simple-enabled-checkbox"
            checked={draftSpec.enabled}
            onChange={(ev) =>
              onChangeSpec({
                ...draftSpec,
                enabled: ev.target.checked,
              })
            }
            disabled={disabled}
            style={{ width: "20px", height: "20px", flexShrink: 0 }}
          />
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.enabledLabel}
          </span>
        </label>

      </div>
      </div>
      <details hidden={step !== undefined && step !== 2}>
        <summary>{ru ? "Дополнительно · Приоритет и код" : "Advanced · Priority and ID"}</summary>
        <label
          className="field-group stack-xs"
          htmlFor="simple-priority-field"
          style={{ flex: "1 1 120px", minWidth: 0 }}
        >
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.priorityLabel}
          </span>
          <input
            id="simple-priority-field"
            type="number"
            min={0}
            max={1000}
            className="input"
            data-testid="simple-priority-input"
            value={Number.isNaN(draftSpec.priority) ? "" : draftSpec.priority ?? 0}
            aria-invalid={!validPriority(draftSpec.priority ?? 0)}
            onChange={(ev) => {
              onChangeSpec({ ...draftSpec, priority: ev.target.valueAsNumber });
            }}
            disabled={disabled}
            style={{
              width: "100%",
              maxWidth: "100%",
              minWidth: 0,
              minHeight: "44px",
              boxSizing: "border-box",
            }}
          />
          {!validPriority(draftSpec.priority ?? 0) && <span role="alert">
            {ru ? "Введите целое число от 0 до 1000." : "Enter an integer from 0 to 1000."}
          </span>}
        </label>
      {/* Core Metadata */}
      {generatedId && (
        <button type="button" className="btn" aria-expanded={showCode}
          aria-controls="simple-rule-code" onClick={() => setShowCode(!showCode)}>
          {ru ? "Показать код" : "Advanced"} {showCode ? "▴" : "▾"}
        </button>
      )}
      <label id="simple-rule-code" className="field-group stack-xs" htmlFor="simple-rule-id-field"
        style={{ display: generatedId && !showCode ? "none" : undefined, minWidth: 0 }}>
        <span className="text-xs" style={{ fontWeight: 600 }}>
          {copy.ruleIdLabel}
        </span>
        <input
          id="simple-rule-id-field"
          type="text"
          className="input"
          data-testid="simple-rule-id-input"
          value={draftSpec.ruleId}
          aria-invalid={!draftSpec.ruleId.trim() || draftSpec.ruleId.trim() === "__new__" ||
            Array.from(draftSpec.ruleId.trim()).length > 128 || /[<>\x00-\x1f\x7f-\x9f]/.test(draftSpec.ruleId)}
          onChange={(ev) =>
            onChangeSpec({
              ...draftSpec,
              ruleId: ev.target.value,
            })
          }
          disabled={disabled}
          style={{
            width: "100%",
            maxWidth: "100%",
            minWidth: 0,
            minHeight: "44px",
            boxSizing: "border-box",
          }}
        />
      </label>

      </details>
    </section>
  );
}

export default RuleSimpleEditorPanel;

// Read only validated candidates, including the advanced editor's nested expressions.
export function RuleSentence({ spec, locale, group, saved = false }: {
  spec: RuleSpec; locale: "ru" | "en"; group?: string; saved?: boolean;
}) {
  const ru = locale === "ru";
  const i = ru ? 0 : 1;
  const copy = COPY[locale];
  const terms = new Map<string, string>([
    ["MESSAGE", copy.triggerMessage], ["JOIN_OBSERVED", copy.triggerJoin],
    ["MODERATION_FACT", copy.triggerFact],
    ["TELEGRAM_MEMBERSHIP_PRESENT", ru ? "Участник в группе" : "Member present"],
    ["TELEGRAM_MEMBERSHIP_ABSENT", ru ? "Участник вне группы" : "Member absent"],
    ["GROUP_MESSAGE_BURST", ru ? "Всплеск сообщений группы" : "Group message burst"],
    ["FLOOD_THRESHOLD_EXCEEDED", ru ? "Превышен порог флуда" : "Flood threshold exceeded"],
  ]);
  function condition(p: RulePredicate): string {
    if (p.op === "not" && p.arg) return (ru ? "НЕ " : "NOT ") + "(" + condition(p.arg) + ")";
    if (p.op === "any" && p.args?.length && p.args.every(x => x.field === "event.text" && x.op === "contains")) {
      return (ru ? "текст содержит любое из значений " : "text contains any of ") +
        p.args.map(x => "«" + x.value + "»").join(", ");
    }
    if (p.args) {
      const join = p.op === "all" ? (ru ? " И " : " AND ") : (ru ? " ИЛИ " : " OR ");
      return "(" + p.args.map(condition).join(join) + ")";
    }
    const field = p.field === "subject.isBot" ? (ru ? "Автор — бот" : "Author is a bot")
      : labels[p.field as Field]?.[i] ?? p.field;
    const value = [p.value].flat().map(v => {
      if (typeof v === "boolean") return v ? (ru ? "да" : "yes") : (ru ? "нет" : "no");
      if (typeof v !== "string") return String(v);
      return "«" + (p.field === "fact.kind" || p.field === "event.type" ? terms.get(v) ?? v : v) + "»";
    }).join(", ");
    return [field, opLabels[p.op as keyof typeof opLabels]?.[i].toLowerCase() ?? p.op, value].join(" ");
  }
  const actions = spec.actions.map(a => a.type === "restrict"
    ? (ru ? "запретить писать на " : "restrict messages for ") + a.durationSeconds + (ru ? " с" : " s")
    : actionLabel(a.type as SimpleActionType, copy)?.toLowerCase() ?? a.type);
  return <aside className="rule-sentence stack-xs" data-testid="rule-sentence">
    {!saved && <strong>{ru ? "Предпросмотр без отправки" : "Preview without sending"}</strong>}
    {group && <small>{ru ? "Группа" : "Group"} · <bdi>{group}</bdi></small>}
    <div>{ru ? "Событие" : "Event"} · {terms.get(spec.trigger) ?? spec.trigger}</div>
    <div>{ru ? "Условие" : "Condition"} · {condition(spec.predicate)}</div>
    {saved && <strong>{ru ? "Действия" : "Actions"}</strong>}
    <ol aria-label={ru ? "Действия" : "Actions"}>{actions.map((a, i) => <li key={i}>{a}</li>)}</ol>
    {!saved && <small>{!spec.enabled ? (ru ? "Правило выключено." : "Rule disabled.") : (ru
      ? "Это описание настройки. Сохранение черновика не меняет действующие правила."
      : "This describes the configuration. Saving a draft leaves active rules unchanged.")}</small>}
  </aside>;
}
