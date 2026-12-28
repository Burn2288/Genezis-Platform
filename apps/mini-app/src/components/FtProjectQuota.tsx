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
      <h3>{ru?"Тариф нового проекта":"New project plan"} · {quota.plan_tier}</h3>
      <p role="status">
        {ru?"Занято проектов":"Projects used"} · {used}
        {max === null
          ? (ru ? " · Лимит проектов не задан" : " · Project limit not configured")
          : <>
              {ru ? " из " : " of "}{max} · {used >= max
                ? (ru ? "Создание недоступно, лимит исчерпан" : "Creation blocked, limit reached")
                : (ru ? `Можно создать ещё ${max - used}` : `${max - used} remaining`)}
            </>}
      </p>
      <div className="r7-quota">
        {([
          [ru?"Правила":"Rules",limits.max_rules,ru?"Правила автоматизации проекта связывают событие с условиями и действиями.":"Automation rules connect events with conditions and actions."],
          [ru?"Ресурсы":"Resources",limits.max_resources,ru?"Подключаемые ресурсы проекта, например группы и каналы.":"Project resources such as groups and channels."],
          [ru?"Экспорты за сутки":"Daily exports",limits.max_exports_per_day,ru?"Суточный лимит выгрузок проекта. Точное время сброса здесь недоступно.":"Daily project export limit. The reset time is unavailable."]
        ] as const).map(([label,n,hint])=><details key={label}>
          <summary>{label}<strong>{n}</strong><span>?</span></summary>
          <small>{hint}</small></details>)}
      </div>
    </section>
  );
}
