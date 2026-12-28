import type { RuleSpec } from "../api/ruleEditor";

type Props = {
  locale: "ru" | "en";
  drafts: readonly { spec: RuleSpec; number: number }[];
  onPick: (spec: RuleSpec) => void;
  disabled: boolean;
};

export function PreparedRulePicker({ locale, drafts, onPick, disabled }: Props) {
  if (!drafts.length) return null;
  const ru = locale === "ru";
  const triggers = new Map([
    ["MESSAGE", ru ? "Сообщение" : "Message"],
    ["JOIN_OBSERVED", ru ? "Вступление в группу" : "Group join"],
    ["MODERATION_FACT", ru ? "Факт модерации" : "Moderation fact"],
  ]);
  const reactions = new Map([
    ["warn", ru ? "Предупреждение" : "Warning"],
    ["review", ru ? "На проверку" : "Queue for review"],
    ["restrict", ru ? "Временное ограничение" : "Temporary restriction"],
  ]);

  return <section className="card-subtle stack-xs" data-testid="prepared-rule-picker">
    <h3>{ru ? "Локальные заготовки" : "Local drafts"} · {drafts.length}</h3>
    <p>{ru
      ? "Выбранная заготовка заменит содержимое редактора. Правило не сохранится и не опубликуется автоматически."
      : "Choosing a draft replaces the editor contents. The rule won’t be saved or published automatically."}</p>
    {drafts.map(({ spec, number }) => (
      <button key={spec.ruleId} type="button" className="btn touch-target"
        data-testid="prepared-rule-pick" disabled={disabled} onClick={() => onPick(spec)}
        style={{ width: "100%", whiteSpace: "normal", overflowWrap: "anywhere", textAlign: "start" }}>
        {ru ? "№" : "#"}{number} · {triggers.get(spec.trigger) ?? spec.trigger}
        {" → "}{spec.actions.map(action => reactions.get(action.type) ?? action.type).join(" → ")}
        {" · "}{ru ? "Приоритет" : "Priority"} {spec.priority}
      </button>
    ))}
  </section>;
}
