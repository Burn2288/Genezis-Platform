import type { Ref } from "react";
import { routeToPath } from "../router";
import type { EntitlementSnapshotWire } from "../api/portal";

type Props = {
  project: string;
  plan?: EntitlementSnapshotWire;
  usageRef?: Ref<HTMLDetailsElement>;
  ru: boolean;
};

type AccessProps = {
  ru: boolean;
  project?: string;
  access: "unselected" | "denied" | "unavailable";
  canOpenTeam: boolean;
};

function ChooseProject({ ru }: { ru: boolean }) {
  return (
    <a className="btn btn-secondary" href={routeToPath({ kind: "projects" })}>
      {ru ? "Выбрать проект" : "Choose a project"}
    </a>
  );
}

export function ProfilePlanAccess({ ru, project, access, canOpenTeam }: AccessProps) {
  const selected = access !== "unselected";
  const message = {
    unselected: ru ? "Выберите проект, чтобы проверить доступ к тарифу и лимитам."
      : "Choose a project to check access to its plan and limits.",
    denied: ru ? "В выбранном проекте нет доступа к тарифу и лимитам. Обратитесь к администратору проекта или выберите другой проект."
      : "You do not have access to this project’s plan and limits. Contact a project administrator or choose another project.",
    unavailable: ru ? "Не удалось проверить доступ к тарифу и лимитам выбранного проекта."
      : "Could not check access to the selected project’s plan and limits.",
  };
  return (
    <section className="stack-sm" data-testid="profile-plan-access">
      <h3>{ru ? "Тариф и лимиты" : "Plan and limits"}{selected && project && <> · <bdi>{project}</bdi></>}</h3>
      <p role="status">{message[access]}</p>
      <ChooseProject ru={ru} />
      {selected && canOpenTeam && (
        <a className="btn btn-secondary" href={routeToPath({ kind: "team" })}>
          {ru ? "Открыть команду проекта" : "View project team"}
        </a>
      )}
    </section>
  );
}

const count = (value: number) => Number.isSafeInteger(value) && value >= 0;

function PlanUsage({ plan, ru, usageRef }: Omit<Props, "project">) {
  const tier = plan?.plan_tier;
  const title = tier === "FREE" ? "Free" : tier === "PRO" ? "Pro" : tier === "ENTERPRISE" ? "Enterprise" : null;
  const limits = plan?.limits;
  if (!plan || !title || !limits || !count(plan.version) || !plan.version ||
      typeof limits.custom_spaces_enabled !== "boolean" ||
      ![plan.rules_used, plan.resources_used, plan.exports_used, limits.max_rules,
        limits.max_resources, limits.max_exports_per_day, limits.retention_days].every(count)) {
    return (
      <>
        <p role="status">{ru ? "Данные тарифа недоступны. Обновите профиль или выберите другой проект."
          : "Plan details unavailable. Refresh the profile or choose another project."}</p>
        <ChooseProject ru={ru} />
      </>
    );
  }

  const quotas = [
    { label: ru ? "Правила" : "Rules", used: plan.rules_used, max: limits.max_rules },
    { label: ru ? "Ресурсы" : "Resources", used: plan.resources_used, max: limits.max_resources },
    { label: ru ? "Экспорты за сутки" : "Daily exports", used: plan.exports_used, max: limits.max_exports_per_day },
  ];
  const exhausted = quotas.filter(({ used, max }) => used === max);
  const exceeded = quotas.filter(({ used, max }) => used > max);
  return (
    <>
      <strong data-testid="profile-plan-tier">{title}</strong>
      <div role="status" aria-atomic="true" data-testid="profile-plan-status">
        <span className="muted">{ru ? "Версия тарифа" : "Plan version"} · {plan.version}</span>
        {exceeded.length > 0 && (
          <div>{ru ? "Сверх лимита" : "Over limit"} · {exceeded.map(q => q.label).join(", ")}</div>
        )}
        {exhausted.length > 0 && (
          <div>{ru ? "Лимит исчерпан" : "Limit reached"} · {exhausted.map(q => q.label).join(", ")}</div>
        )}
        {!exceeded.length && !exhausted.length && (
          <div>{ru ? "По всем трём квотам есть остаток" : "All three quotas have capacity"}</div>
        )}
      </div>
      <details ref={usageRef}>
        <summary style={{ cursor: "pointer", paddingBlock: 12 }}>
          {ru ? "Использование и лимиты" : "Usage and limits"}
        </summary>
        <dl className="stack-sm" style={{ margin: 0 }} data-testid="profile-plan-limits">
          {quotas.map(({ label, used, max }) => (
            <div key={label}>
              <dt>{label}</dt>
              <dd style={{ margin: 0 }}>
                {max > 0 && (
                  <meter
                    aria-label={label}
                    aria-valuetext={ru ? `${used} из ${max}` : `${used} of ${max}`}
                    max={max}
                    value={Math.min(used, max)}
                    style={{ display: "block", width: "100%", height: 12 }}
                  />
                )}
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

export function ProfilePlan({ project, plan, ru, usageRef }: Props) {
  return (
    <section className="stack-sm" style={{ minWidth: 0, overflowWrap: "anywhere" }} data-testid="profile-plan">
      <h3>{ru ? "Тариф проекта" : "Project plan"} · <bdi>{project}</bdi></h3>
      <PlanUsage usageRef={usageRef} plan={plan} ru={ru} />
    </section>
  );
}
