import type { RuleSpec } from "../api/ruleEditor";
import { StatusBadge } from "./StatusBadge";

export interface RuleSimpleEditorPanelProps {
  locale: "ru" | "en";
  draftSpec: RuleSpec;
  canDraft: boolean;
  busy: boolean;
  isComplexPredicate: boolean;
  onChangeSpec: (next: RuleSpec) => void;
}

type SimpleOp = "contains" | "eq" | "gt" | "gte";
type SimpleField = "event.text" | "event.type" | "fact.kind" | "fact.count";
type SimpleActionType = "warn" | "review" | "restrict";
type SimpleTrigger = "MESSAGE" | "JOIN_OBSERVED" | "MODERATION_FACT";

const TRIGGERS: readonly SimpleTrigger[] = [
  "MESSAGE",
  "JOIN_OBSERVED",
  "MODERATION_FACT",
];

const SIMPLE_OPS: readonly SimpleOp[] = ["contains", "eq", "gt", "gte"];

const SIMPLE_FIELDS: readonly SimpleField[] = [
  "event.text",
  "event.type",
  "fact.kind",
  "fact.count",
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
    heading: "Простой конструктор правила",
    subtitle:
      "Настройка триггера, одного условия и действия. Изменения синхронизируются с расширенным JSON-редактором.",
    readOnlyNotice:
      "Режим просмотра: редактирование и сохранение черновиков правил требуют право rule.draft.",
    complexPreservedTitle: "Сложное условие сохранено без изменений",
    complexPreservedBody:
      "В этом правиле используется составное условие (all / any / not / regex) или несколько действий. Простой режим не перезаписывает их — редактируйте выражение в расширенном JSON-режиме.",
    ruleIdLabel: "Идентификатор правила (ruleId)",
    triggerLabel: "Триггер события",
    enabledLabel: "Правило активно (enabled)",
    priorityLabel: "Приоритет (0–1000)",
    predicateHeading: "Условие срабатывания",
    opLabel: "Оператор",
    fieldLabel: "Поле события",
    valueLabel: "Значение для сравнения",
    actionHeading: "Действие при срабатывании",
    actionTypeLabel: "Тип действия",
    restrictSecondsLabel: "Длительность ограничения (сек.)",
    triggerMessage: "Сообщение (MESSAGE)",
    triggerJoin: "Наблюдение входа (JOIN_OBSERVED)",
    triggerFact: "Факт модерации (MODERATION_FACT)",
    actionWarn: "Предупреждение (warn)",
    actionReview: "Отправка на проверку (review)",
    actionRestrict: "Временное ограничение (restrict)",
  },
  en: {
    heading: "Simple Rule Builder",
    subtitle:
      "Configure trigger, single predicate, and action. Changes stay synchronized with the Advanced JSON editor.",
    readOnlyNotice:
      "Read-only view: editing and saving rule drafts require the rule.draft capability.",
    complexPreservedTitle: "Complex predicate preserved untouched",
    complexPreservedBody:
      "This rule uses a composite predicate (all / any / not / regex) or multiple actions. Simple mode keeps them read-only — edit the expression in Advanced JSON mode.",
    ruleIdLabel: "Rule identifier (ruleId)",
    triggerLabel: "Event trigger",
    enabledLabel: "Rule enabled",
    priorityLabel: "Priority (0–1000)",
    predicateHeading: "Match Predicate",
    opLabel: "Operator",
    fieldLabel: "Event field",
    valueLabel: "Comparison value",
    actionHeading: "Rule Action",
    actionTypeLabel: "Action type",
    restrictSecondsLabel: "Restriction duration (seconds)",
    triggerMessage: "Message (MESSAGE)",
    triggerJoin: "Join observed (JOIN_OBSERVED)",
    triggerFact: "Moderation fact (MODERATION_FACT)",
    actionWarn: "Warn (warn)",
    actionReview: "Queue for review (review)",
    actionRestrict: "Temporary restriction (restrict)",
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

function parseSimpleOp(raw: unknown): SimpleOp {
  if (raw === "contains" || raw === "eq" || raw === "gt" || raw === "gte") {
    return raw;
  }
  return "contains";
}

function parseSimpleField(raw: unknown): SimpleField {
  if (
    raw === "event.text" ||
    raw === "event.type" ||
    raw === "fact.kind" ||
    raw === "fact.count"
  ) {
    return raw;
  }
  return "event.text";
}

function parseSimpleAction(raw: unknown): SimpleActionType {
  if (raw === "warn" || raw === "review" || raw === "restrict") {
    return raw;
  }
  return "warn";
}

function coercePredicateValue(op: SimpleOp, field: SimpleField, rawText: string): string | number {
  if (op === "gt" || op === "gte" || field === "fact.count") {
    const parsed = Number.parseInt(rawText, 10);
    if (!Number.isFinite(parsed) || parsed < 0) {
      return 0;
    }
    return Math.min(128, parsed);
  }
  return rawText;
}

export function RuleSimpleEditorPanel({
  locale,
  draftSpec,
  canDraft,
  busy,
  isComplexPredicate,
  onChangeSpec,
}: RuleSimpleEditorPanelProps) {
  const copy = COPY[locale];

  const predRaw = (draftSpec.predicate ?? {}) as unknown as Record<string, unknown>;
  const currentOp = parseSimpleOp(predRaw.op);
  const currentField = parseSimpleField(predRaw.field);
  const currentValueText =
    predRaw.value === undefined || predRaw.value === null ? "" : String(predRaw.value);

  const firstActionRaw = (draftSpec.actions[0] ?? { type: "warn" }) as unknown as Record<
    string,
    unknown
  >;
  const currentActionType = parseSimpleAction(firstActionRaw.type);
  const currentRestrictSeconds =
    typeof firstActionRaw.durationSeconds === "number" &&
    Number.isFinite(firstActionRaw.durationSeconds)
      ? firstActionRaw.durationSeconds
      : 3600;

  const disabled = !canDraft || busy;
  const predicateDisabled = disabled || isComplexPredicate;
  const fact = draftSpec.trigger === "MODERATION_FACT";
  const fields = SIMPLE_FIELDS.filter((field) =>
    field === "event.type" || (field === "event.text" ? draftSpec.trigger === "MESSAGE" : fact));
  const ops = SIMPLE_OPS.filter((op) => fact || op === "contains" || op === "eq");

  const updatePredicate = (nextOp: SimpleOp, nextField: SimpleField, nextRawValue: string) => {
    if (isComplexPredicate) {
      return;
    }
    const effectiveField = nextOp === "gt" || nextOp === "gte" ? "fact.count" : nextField;
    const coercedVal = coercePredicateValue(nextOp, effectiveField, nextRawValue);
    onChangeSpec({
      ...draftSpec,
      predicate: {
        op: nextOp,
        field: effectiveField,
        value: coercedVal,
      } as unknown as RuleSpec["predicate"],
    });
  };

  const updateAction = (nextType: SimpleActionType, nextDurationSecs: number) => {
    if (isComplexPredicate) {
      return;
    }
    const safeSecs = Math.max(1, Math.min(2_592_000, Math.floor(nextDurationSecs) || 3600));
    const nextAction =
      nextType === "restrict"
        ? { type: "restrict", durationSeconds: safeSecs, dimension: "sendMessages" }
        : { type: nextType };
    onChangeSpec({
      ...draftSpec,
      actions: [nextAction] as unknown as RuleSpec["actions"],
    });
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
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <h2 style={{ margin: 0, fontSize: "1.0625rem" }}>{copy.heading}</h2>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {copy.subtitle}
        </p>
      </div>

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

      {/* Core Metadata */}
      <label className="field-group stack-xs" htmlFor="simple-rule-id-field">
        <span className="text-xs" style={{ fontWeight: 600 }}>
          {copy.ruleIdLabel}
        </span>
        <input
          id="simple-rule-id-field"
          type="text"
          className="input"
          data-testid="simple-rule-id-input"
          value={draftSpec.ruleId}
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
          ? "Смена события заменит условие на проверку типа выбранного события."
          : "Changing the event resets the condition to match the selected event type."}</small>
      </label>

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
            value={draftSpec.priority}
            onChange={(ev) => {
              const n = Number.parseInt(ev.target.value, 10);
              const clamped = Number.isFinite(n) ? Math.max(0, Math.min(1000, n)) : 0;
              onChangeSpec({ ...draftSpec, priority: clamped });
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
        </label>
      </div>

      {/* Simple Predicate Controls */}
      <div
        className="card-subtle rules-card stack-xs"
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <strong className="text-sm">{copy.predicateHeading}</strong>

        <label className="field-group stack-xs" htmlFor="simple-predicate-op-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.opLabel}
          </span>
          <select
            id="simple-predicate-op-field"
            className="select"
            data-testid="simple-predicate-op-select"
            value={currentOp}
            onChange={(ev) =>
              updatePredicate(ev.target.value as SimpleOp,
                ev.target.value === "contains" && currentField === "fact.count" ? "fact.kind" : currentField,
                currentValueText)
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
            {ops.map((op) => (
              <option key={op} value={op}>
                {op}
              </option>
            ))}
          </select>
        </label>

        <label className="field-group stack-xs" htmlFor="simple-predicate-field-select">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.fieldLabel}
          </span>
          <select
            id="simple-predicate-field-select"
            className="select"
            data-testid="simple-predicate-field-select"
            value={currentField}
            onChange={(ev) => {
              const field = ev.target.value as SimpleField;
              const op = field === "fact.count"
                ? (currentOp === "contains" ? "eq" : currentOp)
                : (currentOp === "gt" || currentOp === "gte" ? "eq" : currentOp);
              updatePredicate(op, field, currentValueText);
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
            {fields.map((field) => (
              <option key={field} value={field}>
                {field}
              </option>
            ))}
          </select>
        </label>

        <label className="field-group stack-xs" htmlFor="simple-predicate-value-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.valueLabel}
          </span>
          <input
            id="simple-predicate-value-field"
            type="text"
            className="input"
            data-testid="simple-predicate-value-input"
            value={currentValueText}
            onChange={(ev) => updatePredicate(currentOp, currentField, ev.target.value)}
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
      </div>

      {/* Action Controls */}
      <div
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
              updateAction(ev.target.value as SimpleActionType, currentRestrictSeconds)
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

        {currentActionType === "restrict" && (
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
              value={currentRestrictSeconds}
              onChange={(ev) =>
                updateAction("restrict", Number.parseInt(ev.target.value, 10) || 3600)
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
        )}
      </div>
    </section>
  );
}

export default RuleSimpleEditorPanel;
