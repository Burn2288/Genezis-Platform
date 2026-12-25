import type { EntitlementSnapshotWire } from "../api/portal";

type Props = {
  project: string;
  plan?: EntitlementSnapshotWire;
  ru: boolean;
};

const count = (value: number) => Number.isSafeInteger(value) && value >= 0;

function PlanUsage({ plan, ru }: Pick<Props, "plan" | "ru">) {
  const tier = plan?.plan_tier;
  const title = tier === "FREE" ? "Free" : tier === "PRO" ? "Pro" : tier === "ENTERPRISE" ? "Enterprise" : null;
  const limits = plan?.limits;
  if (!plan || !title || !limits || !count(plan.version) || !plan.version ||
      typeof limits.custom_spaces_enabled !== "boolean" ||
      ![plan.rules_used, plan.resources_used, plan.exports_used, limits.max_rules,
        limits.max_resources, limits.max_exports_per_day, limits.retention_days].every(count)) {
    return <p role="status">{ru ? "Данные тарифа недоступны. Обновите профиль."
      : "Plan details unavailable. Refresh the profile."}</p>;
  }

  const quotas = [
    { label: ru ? "Правила" : "Rules", used: plan.rules_used, max: limits.max_rules },
    { label: ru ? "Ресурсы" : "Resources", used: plan.resources_used, max: limits.max_resources },
    { label: ru ? "Экспорты за сутки" : "Daily exports", used: plan.exports_used, max: limits.max_exports_per_day },
  ];
  return (
    <>
      <strong data-testid="profile-plan-tier">{title}</strong>
      <details>
        <summary style={{ cursor: "pointer", paddingBlock: 12 }}>
          {ru ? "Использование и лимиты" : "Usage and limits"}
        </summary>
        <dl className="stack-sm" style={{ margin: 0 }} data-testid="profile-plan-limits">
          {quotas.map(({ label, used, max }) => (
            <div key={label}>
              <dt>{label}</dt>
              <dd style={{ margin: 0 }}>
                {used} {ru ? "из" : "of"} {max} · {used > max
                  ? (ru ? `Превышение на ${used - max}` : `${used - max} over limit`)
                  : used === max
                    ? (ru ? "Лимит исчерпан" : "Limit reached")
                    : (ru ? `Осталось ${max - used}` : `${max - used} left`)}
              </dd>
            </div>
          ))}
          <div>
            <dt>{ru ? "Срок хранения в днях" : "Retention in days"}</dt>
            <dd style={{ margin: 0 }}>{limits.retention_days}</dd>
          </div>
          <div>
            <dt>{ru ? "Свои пространства" : "Custom spaces"}</dt>
            <dd style={{ margin: 0 }}>{limits.custom_spaces_enabled
              ? (ru ? "Доступны" : "Included") : (ru ? "Не входят в тариф" : "Not included")}</dd>
          </div>
        </dl>
      </details>
    </>
  );
}

export function ProfilePlan({ project, plan, ru }: Props) {
  return (
    <section className="stack-sm" data-testid="profile-plan">
      <h3>{ru ? "Тариф проекта" : "Project plan"} · <bdi>{project}</bdi></h3>
      <PlanUsage plan={plan} ru={ru} />
    </section>
  );
}
