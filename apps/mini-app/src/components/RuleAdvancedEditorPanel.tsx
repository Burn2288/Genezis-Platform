import type { RulePredicate, RuleSpec } from "../api/ruleEditor";
import { validDraft } from "../screens/ruleDraftValidation";

export interface RuleAdvancedEditorPanelProps {
  spec: RuleSpec | null;
  onReset: () => void;
  locale: "ru" | "en";
  jsonText: string;
  parseError: string | null;
  canDraft: boolean;
  busy: boolean;
  onChangeJsonText: (next: string) => void;
  onFormatJson: () => void;
  onApplyJson: () => void;
}

interface AdvancedEditorCopy {
  readonly heading: string;
  readonly subtitle: string;
  readonly readOnlyNotice: string;
  readonly textareaLabel: string;
  readonly formatBtn: string;
  readonly applyBtn: string;
  readonly schemaHint: string;
}

const COPY: Record<"ru" | "en", AdvancedEditorCopy> = {
  ru: {
    heading: "Расширенный JSON-редактор (RuleSpec)",
    subtitle:
      "Прямое редактирование канонического RuleSpec JSON (включая составные условия all / any / not / regex и несколько действий).",
    readOnlyNotice:
      "Режим просмотра: изменение JSON и сохранение черновика требуют право rule.draft.",
    textareaLabel: "Канонический JSON спецификации правила (limitsVersion: 2)",
    formatBtn: "Форматировать JSON",
    applyBtn: "Применить JSON в черновик",
    schemaHint:
      "Серверная валидация и компиляция регулярных выражений выполняются строго при сохранении черновика.",
  },
  en: {
    heading: "Advanced JSON Editor (RuleSpec)",
    subtitle:
      "Direct editing of canonical RuleSpec JSON (including composite all / any / not / regex predicates and multiple actions).",
    readOnlyNotice:
      "Read-only view: editing JSON and saving drafts require the rule.draft capability.",
    textareaLabel: "Canonical RuleSpec JSON (limitsVersion: 2)",
    formatBtn: "Format JSON",
    applyBtn: "Apply JSON to Draft",
    schemaHint:
      "Authoritative schema validation and regex compilation run strictly on the server when saving the draft.",
  },
};

export function RuleAdvancedEditorPanel({
  locale,
  spec,
  onReset,
  jsonText,
  parseError,
  canDraft,
  busy,
  onChangeJsonText,
  onFormatJson,
  onApplyJson,
}: RuleAdvancedEditorPanelProps) {
  const copy = COPY[locale];
  const disabled = !canDraft || busy;

  return (
    <section
      className="card rules-card stack-sm"
      data-testid="rule-advanced-editor-panel"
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

      {spec && <NotificationSettings spec={spec} ru={locale === "ru"} disabled={disabled}
        change={next => onChangeJsonText(JSON.stringify(next, null, 2))} />}
      <label className="field-group stack-xs" htmlFor="advanced-json-field">
        <span className="text-xs" style={{ fontWeight: 600 }}>
          {copy.textareaLabel}
        </span>
        <textarea
          id="advanced-json-field"
          className="input"
          data-testid="advanced-json-textarea"
          rows={12}
          spellCheck={false}
          value={jsonText}
          onChange={(ev) => onChangeJsonText(ev.target.value)}
          disabled={disabled}
          style={{
            width: "100%",
            maxWidth: "100%",
            minWidth: 0,
            boxSizing: "border-box",
            fontFamily: "var(--font-mono, ui-monospace, SFMono-Regular, Menlo, monospace)",
            fontSize: "0.8125rem",
            resize: "vertical",
          }}
        />
      </label>

      {parseError !== null && (
        <div
          className="card-subtle state-panel--danger text-xs"
          data-testid="advanced-json-error"
          role="alert"
          style={{
            minWidth: 0,
            maxWidth: "100%",
            boxSizing: "border-box",
            overflowWrap: "anywhere",
          }}
        >
          {parseError}
        </div>
      )}

      <div
        className="row-wrap"
        style={{ display: "flex", flexWrap: "wrap", gap: "8px", minWidth: 0 }}
      >
        <button
          type="button"
          className="btn btn-secondary touch-target"
          data-testid="advanced-format-btn"
          disabled={disabled || !spec}
          onClick={onFormatJson}
          style={{
            minHeight: "44px",
            flex: "1 1 140px",
            maxWidth: "100%",
            boxSizing: "border-box",
          }}
        >
          {copy.formatBtn}
        </button>
        <button
          type="button"
          className="btn btn-primary touch-target"
          data-testid="advanced-apply-json-btn"
          disabled={disabled || !spec}
          onClick={onApplyJson}
          style={{
            minHeight: "44px",
            flex: "1 1 140px",
            maxWidth: "100%",
            boxSizing: "border-box",
          }}
        >
          {copy.applyBtn}
        </button>
      </div>

      {canDraft && <button type="button" className="btn" disabled={busy}
        data-testid="advanced-reset" onClick={onReset}>
        {locale === "ru" ? "Отменить правки после применения JSON" : "Revert to last applied JSON"}
      </button>}
      <p className="text-xs text-muted" style={{ margin: 0 }}>
        {copy.schemaHint}
      </p>
    </section>
  );
}

export default RuleAdvancedEditorPanel;

// A fact guard belongs to the entire predicate. Never silently drop it when
// removing warn, or infer eligibility from an OR branch or a negated leaf.
function mentionsEligibility(node: RulePredicate): boolean {
  return node.field === "fact.notificationEligible" ||
    !!node.args?.some(mentionsEligibility) || (!!node.arg && mentionsEligibility(node.arg));
}

// A positive conjunct is required on the path to any successful match.
// Other forms remain editable without claiming the guard is enforced.
function requiresEligibility(node: RulePredicate): boolean {
  if (node.op === "eq") return node.field === "fact.notificationEligible" && node.value === true;
  if (node.op === "all") return !!node.args?.some(requiresEligibility);
  return node.op === "any" && !!node.args?.length && node.args.every(requiresEligibility);
}

function NotificationSettings({ spec, ru, disabled, change }: {
  spec: RuleSpec; ru: boolean; disabled: boolean; change: (next: RuleSpec) => void;
}) {
  const others = spec.actions.filter(a => a.type !== "warn");
  const warnings = spec.actions.length - others.length;
  const next = { ...spec, actions: warnings ? (others.length ? others : [{ type: "review" }])
    : [...spec.actions, { type: "warn" }] };
  const predicate = spec.predicate;
  const eligibility = { op: "eq", field: "fact.notificationEligible", value: true };
  const guarded = { ...spec, predicate: { op: "all", args: predicate.op === "all"
    ? [...(predicate.args ?? []), eligibility] : [predicate, eligibility] } };
  const toggleLabel = !warnings ? (ru ? "Добавить предупреждение" : "Add warning")
    : others.length ? (ru ? "Убрать предупреждения" : "Remove warnings")
    : (ru ? "Заменить предупреждение проверкой" : "Replace warning with review");
  return <section className="card-subtle stack-xs" data-testid="advanced-notifications">
    <strong>{ru ? "Уведомление участника" : "Member notification"}</strong>
    <ol>{spec.actions.map((a, i) => <li key={i}>{a.type === "warn" ? (ru ? "Предупредить" : "Warn") :
      a.type === "review" ? (ru ? "На проверку" : "Review") : a.type === "restrict" ?
      (ru ? "Ограничить" : "Restrict") : (ru ? "Другое действие" : "Other action")}</li>)}</ol>
    <p>{ru ? "Сохранение и предпросмотр ничего не отправляют. Получателя определяет событие."
      : "Saving and preview send nothing. The event determines the recipient."}</p>
    <button type="button" className="btn" data-testid="toggle-warning"
      disabled={disabled || !validDraft(next)} onClick={() => change(next)}>{toggleLabel}</button>
    {warnings > 0 && <p role="status" data-testid="warning-channel">
      {ru ? "Канал отправки предупреждений участникам не подключён. Статус операции доступен в истории срабатываний."
        : "Member warning delivery is not connected. Check the operation in match history."}
    </p>}
    {warnings > 0 && spec.trigger === "MODERATION_FACT" && <>
      <p>{ru ? "Для антифлуда действует лимит одного предупреждения участнику за 24 часа в сообществе. Предварительное разрешение не подтверждает отправку."
        : "Flood warnings are limited to one per member per community in 24 hours. Preliminary eligibility does not confirm dispatch."}</p>
      <p>{ru
        ? "Сохраните черновик и сравните два примера флуда в предпросмотре. В обоих 8 сообщений, но разрешение на предупреждение разное."
        : "Save the draft and compare both flood samples in preview. Each has 8 messages but different notification eligibility."}</p>
      {requiresEligibility(predicate) ?
        <small data-testid="eligibility-present">{ru
          ? "Для совпадения требуется предварительное разрешение. Условие влияет на все действия правила."
          : "A match requires preliminary eligibility. This condition affects every action in the rule."}</small>
        : mentionsEligibility(predicate) ?
        <small data-testid="eligibility-present">{ru
          ? "В JSON уже есть fact.notificationEligible. Проверьте его значение и положение в условии."
          : "The JSON already contains fact.notificationEligible. Check its value and position in the condition."}</small>
        : <>
          <small>{ru ? "Условие разрешения применяется ко всем действиям. Если поле отсутствует, правило не совпадёт. Для независимой проверки создайте отдельное правило."
            : "Eligibility applies to every action. Missing eligibility prevents a match. Use a separate rule for independent review."}</small>
          <button type="button" className="btn" data-testid="require-eligibility"
            disabled={disabled || !validDraft(guarded)} onClick={() => change(guarded)}>
            {ru ? "Требовать разрешение на уведомление" : "Require notification eligibility"}
          </button>
        </>}
    </>}
  </section>;
}
