export interface RuleAdvancedEditorPanelProps {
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
          disabled={disabled}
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
          disabled={disabled}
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

      <p className="text-xs text-muted" style={{ margin: 0 }}>
        {copy.schemaHint}
      </p>
    </section>
  );
}

export default RuleAdvancedEditorPanel;
