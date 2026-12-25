import type { PlanLimitsWire } from "../api/portal";

export interface FtProjectQuotaSnapshot {
  readonly projects_used: number;
  readonly max_projects: number | null;
  readonly plan_tier: "FREE";
  readonly limits: PlanLimitsWire;
}

const count = (n: number) => Number.isSafeInteger(n) && n >= 0 && n <= 0xffffffff;

// Display only the server projection for the current owner. Creation always
// rechecks policy inside the server transaction, including after a refresh.
export function FtProjectQuota({ quota, locale }: {
  quota?: FtProjectQuotaSnapshot;
  locale: "ru" | "en";
}) {
  const ru = locale === "ru";
  const limits = quota?.limits;
  if (!quota || quota.plan_tier !== "FREE" || !limits || !count(quota.projects_used) ||
      (quota.max_projects !== null && !count(quota.max_projects)) ||
      ![limits.max_rules, limits.max_resources, limits.max_exports_per_day].every(count)) {
    return <p role="status">{ru ? "Квоты недоступны" : "Quotas unavailable"}</p>;
  }
  const { projects_used: used, max_projects: max } = quota;
  return (
    <section className="stack-sm" data-testid="ft-project-quota">
      <h3>{ru ? "Новый проект" : "New project"} · {quota.plan_tier}</h3>
      <p role="status">
        {ru ? "Ваши проекты" : "Your projects"} · {used}
        {max === null
          ? (ru ? " · Лимит проектов не задан" : " · Project limit not configured")
          : <>
              {ru ? " из " : " of "}{max} · {used >= max
                ? (ru ? "Создание недоступно, лимит исчерпан" : "Creation blocked, limit reached")
                : (ru ? `Можно создать ещё ${max - used}` : `${max - used} remaining`)}
            </>}
      </p>
      <ul>
        <li>{ru ? "Правила" : "Rules"} · {limits.max_rules}</li>
        <li>{ru ? "Ресурсы" : "Resources"} · {limits.max_resources}</li>
        <li>{ru ? "Экспорты за сутки" : "Daily exports"} · {limits.max_exports_per_day}</li>
      </ul>
    </section>
  );
}
