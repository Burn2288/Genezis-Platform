import { createContext, useContext, useState } from "react";
import type { PlanTier } from "../api/portal";
import { PORTAL_COPY } from "../i18n/portalCopy";

// Only ADMIN supplies this scope. Personal plan views retain their existing layout.
export const AdminPlanScope = createContext<{ project: string; change: boolean } | null>(null);

export interface PlanLimitsView {
  readonly max_rules: number;
  readonly max_resources: number;
  readonly max_exports_per_day: number;
  readonly retention_days: number;
  readonly custom_spaces_enabled: boolean;
}

export interface EntitlementSnapshotView {
  readonly plan_id: string;
  readonly tenant_id?: string;
  readonly plan_tier: string;
  readonly rules_used: number;
  readonly resources_used: number;
  readonly exports_used: number;
  readonly limits: PlanLimitsView;
  readonly downgrade_preserved_capabilities: readonly string[];
  readonly entitlement_grants_admin_rights: boolean;
  readonly billing_payments_enabled: boolean;
  readonly downgrade_preserved_data: boolean;
  readonly last_change_reason?: string | null;
  readonly version: number;
  readonly updated_at?: string;
}

export interface QuotaCheckView {
  readonly plan_id?: string;
  readonly plan_tier?: string;
  readonly quota_kind: string;
  readonly allowed: boolean;
  readonly delta?: number;
  readonly consumed?: boolean;
  readonly used: number;
  readonly limit: number;
  readonly remaining: number;
  readonly entitlement_grants_admin_rights?: boolean;
  readonly billing_payments_enabled?: boolean;
}

export type QuotaCheckOutcome = QuotaCheckView | {
  readonly exceeded: true;
  readonly counts?: { remaining: number; limit: number };
  readonly quota_kind: string;
  readonly delta: number;
};

function quotaAdvice(
  check: Extract<QuotaCheckOutcome, { exceeded: true }>,
  plan: EntitlementSnapshotView,
  ru: boolean,
) {
  const daily = check.quota_kind === "exports";
  const [used, max] = daily ? [plan.exports_used, plan.limits.max_exports_per_day]
    : check.quota_kind === "rules" ? [plan.rules_used, plan.limits.max_rules]
    : [plan.resources_used, plan.limits.max_resources];
  const limit = check.counts?.limit ?? max;
  const remaining = check.counts?.remaining ??
    (Number.isSafeInteger(used) && used >= 0 ? Math.max(0, limit - used) : NaN);
  if (!Number.isSafeInteger(remaining) || remaining >= check.delta)
    return ru ? "Обновите данные тарифа и проверьте остаток." : "Refresh the plan to check remaining capacity.";
  if (remaining > 0)
    return ru ? `Укажите не больше ${remaining}.` : `Enter at most ${remaining}.`;
  if (daily && limit > 0 && plan.tenant_id?.startsWith("ft-project-"))
    return ru ? "Суточный лимит экспорта исчерпан. Попробуйте снова после ближайшей полуночи по UTC."
      : "Daily export limit reached. Try again after the next midnight UTC.";
  return ru ? "Лимит исчерпан." : "Limit reached.";
}

export interface PortalAuditView {
  readonly id: string;
  readonly at: string;
  readonly tenant_id?: string;
  readonly actor_id: string;
  readonly command_id: string;
  readonly target_id: string;
  readonly outcome_state: string;
  readonly is_op_lane?: boolean;
  readonly summary: string;
}

export interface PlansEntitlementsPanelProps {
  readonly personalQuota?: { readonly used: number; readonly max: number } | undefined;
  readonly locale: "ru" | "en";
  readonly busy: boolean;
  readonly canCheckQuota: boolean;
  readonly canManagePlan: boolean;
  readonly hasStepUpProof: boolean;
  readonly entitlements: EntitlementSnapshotView | null;
  readonly lastQuotaCheck: QuotaCheckOutcome | null;
  readonly auditLog: readonly PortalAuditView[];
  readonly onCheckQuota: (
    quotaKind: "rules" | "resources" | "exports",
    delta: number,
  ) => void;
  readonly onMintPlanStepUp: (tier: PlanTier) => void;
  readonly onResetProof: () => void;
  readonly initialAssignment: boolean;
  readonly onChangePlan: (tier: PlanTier) => void;
}

const COPY = {
  ru: {
    usageHeading: "Использование лимитов", colMetric: "Показатель", colUsed: "Занято", colLimit: "Лимит",
    metricRules: "Правила", metricResources: "Ресурсы", metricExports: "Экспорт за сутки",
    retentionLabel: "Хранение, дней", remainingLabel: "Осталось",
    quotaHeading: "Хватит ли лимита?", quotaKindLabel: "Что проверить",
    deltaLabel: "Сколько ещё нужно", checkQuotaBtn: "Проверить",
    quotaIdle: "Проверка не расходует лимит.", quotaAllowed: "Лимита хватит", quotaBlocked: "Лимита не хватит",
    targetTierLabel: "Новый тариф", auditHeading: "История действий",
  },
  en: {
    usageHeading: "Usage and limits", colMetric: "Item", colUsed: "Used", colLimit: "Limit",
    metricRules: "Rules", metricResources: "Resources", metricExports: "Daily exports",
    retentionLabel: "Retention, days", remainingLabel: "Remaining",
    quotaHeading: "Is there enough capacity?", quotaKindLabel: "What to check",
    deltaLabel: "Additional quantity", checkQuotaBtn: "Check",
    quotaIdle: "Checking does not use capacity.", quotaAllowed: "Within limit", quotaBlocked: "Over limit",
    targetTierLabel: "New plan", auditHeading: "Activity history",
  },
};

// operator_plan_comparison.py checks these defaults against the Rust model.
// The active project always uses its authorized entitlement snapshot.
const catalog: Record<PlanTier, PlanLimitsView> = {
  FREE: {
    max_rules: 2, max_resources: 2, max_exports_per_day: 1,
    retention_days: 7, custom_spaces_enabled: false,
  },
  PRO: {
    max_rules: 20, max_resources: 10, max_exports_per_day: 20,
    retention_days: 90, custom_spaces_enabled: true,
  },
  ENTERPRISE: {
    max_rules: 200, max_resources: 100, max_exports_per_day: 200,
    retention_days: 365, custom_spaces_enabled: true,
  },
};
const tiers = Object.keys(catalog) as PlanTier[];
function QuotaPreview({ snapshot, tier, locale }: {
  snapshot: EntitlementSnapshotView;
  tier: PlanTier;
  locale: "ru" | "en";
}) {
  const ru = locale === "ru";
  const copy = COPY[locale];
  const limits = catalog[tier];
  const [projects, setProjects] = useState("");
  const [caps, setCaps] = useState([
    "", String(limits.max_rules), String(limits.max_resources), String(limits.max_exports_per_day),
  ]);
  const labels = [ru ? "Проекты" : "Projects", copy.metricRules, copy.metricResources, copy.metricExports];
  const counts = [projects, snapshot.rules_used, snapshot.resources_used, snapshot.exports_used];
  function valid(value: string) {
    return /^[0-9]+$/.test(value) && Number(value) <= 0xffffffff;
  }
  return (
    <fieldset className="stack-sm" data-testid="quota-preview">
      <legend>{ru ? "Расчёт квот" : "Quota preview"} · {tier}</legend>
      <p>{ru
        ? "Введите число проектов и пробные лимиты. Расчёт локальный. При подтверждении тарифа действуют только его стандартные квоты."
        : "Enter a project count and trial limits. This preview is local. Confirming a plan applies only its standard quotas."}</p>
      <label>{ru ? "Проектов сейчас" : "Current project count"}
        <input inputMode="numeric" value={projects} onChange={e => setProjects(e.target.value)} />
      </label>
      {labels.map((label, i) => {
        const count = String(counts[i]);
        const left = Number(caps[i]) - Number(count);
        return (
          <div key={label}>
            <label>{label} · {ru ? "лимит" : "limit"}
              <input inputMode="numeric" value={caps[i]} onChange={e => {
                const value = e.target.value;
                setCaps(old => old.map((cap, index) => index === i ? value : cap));
              }} />
            </label>
            <output aria-label={label}>
              {!valid(count) || !valid(caps[i])
                ? (ru ? "Введите целые числа от 0 до 4294967295" : "Enter integers from 0 to 4294967295")
                : left < 0
                  ? (ru ? `Превышение на ${-left}` : `Over by ${-left}`)
                  : (ru ? `Можно добавить: ${left}` : `Available: ${left}`)}
            </output>
          </div>
        );
      })}
    </fieldset>
  );
}


function PlanComparison({ snapshot, locale }: {
  snapshot: EntitlementSnapshotView;
  locale: "ru" | "en";
}) {
  const ru = locale === "ru";
  const copy = COPY[locale];
  const [choice, choose] = useState<PlanTier>();
  const current = snapshot.plan_tier;
  const other = choice && choice !== current ? choice : current === "FREE" ? "PRO" : "FREE";
  const features: [keyof PlanLimitsView, string][] = [
    ["max_rules", copy.metricRules],
    ["max_resources", copy.metricResources],
    ["max_exports_per_day", copy.metricExports],
    ["retention_days", copy.retentionLabel],
    ["custom_spaces_enabled", ru ? "Свои пространства" : "Custom spaces"],
  ];
  function display(value: number | boolean) {
    if (typeof value === "number") return value;
    return value ? (ru ? "Да" : "Yes") : (ru ? "Нет" : "No");
  }
  const heading = ru ? "Сравнение тарифов" : "Compare plans";
  return (
    <section className="stack-sm" aria-label={heading} data-testid="plan-comparison">
      <h3 style={{ margin: 0 }}>{heading}</h3>
      <div role="group" aria-label={ru ? "Сравнить с тарифом" : "Compare with"}
        style={{ display: "flex", flexWrap: "wrap", gap: 8 }}>
        {tiers.filter((tier) => tier !== current).map((tier) => (
          <button key={tier} type="button" className="btn btn-secondary"
            style={{ minHeight: 44, fontWeight: tier === other ? 700 : 400 }}
            aria-pressed={tier === other} onClick={() => choose(tier)}>
            {tier === other && <span aria-hidden="true">✓ </span>}{tier}
          </button>
        ))}
      </div>
      <table style={{ width: "100%", tableLayout: "fixed", borderCollapse: "collapse",
        fontSize: "0.8125rem", overflowWrap: "anywhere" }}>
        <thead><tr>
          <th scope="col" style={{ width: "40%", textAlign: "left" }}>{ru ? "Функции" : "Features"}</th>
          <th scope="col">{current}</th>
          <th scope="col">{other}</th>
        </tr></thead>
        <tbody>
          {features.map(([key, label]) => (
            <tr key={key} style={{ borderTop: "1px solid var(--border-hairline, #CBD5E1)" }}>
              <th scope="row" style={{ textAlign: "left", paddingBlock: 8, fontWeight: 500 }}>{label}</th>
              <td style={{ textAlign: "center" }}>{display(snapshot.limits[key])}</td>
              <td style={{ textAlign: "center" }}>{display(catalog[other][key])}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <small className="muted">{ru
        ? "Сравнение со стандартными лимитами не меняет ваш тариф."
        : "Comparing standard limits does not change your plan."}</small>
    </section>
  );
}

export function PlansEntitlementsPanel({
  locale,
  busy,
  canCheckQuota, canManagePlan,
  hasStepUpProof,
  personalQuota,
  entitlements,
  lastQuotaCheck,
  auditLog,
  onCheckQuota,
  onMintPlanStepUp, onResetProof, initialAssignment,
  onChangePlan,
}: PlansEntitlementsPanelProps) {
  const copy = COPY[locale];

  const [quotaKind, setQuotaKind] = useState<"rules" | "resources" | "exports">("rules");
  const [deltaInput, setDeltaInput] = useState<string>("1");
  const [targetTier, setTargetTier] = useState<"FREE" | "PRO" | "ENTERPRISE">("PRO");
  const admin = useContext(AdminPlanScope);
  const [tab, selectTab] = useState<"usage" | "compare" | "change">(admin?.change && canManagePlan ? "change" : "usage");
  const usageVisible = !admin || tab === "usage";
  const unchanged = !initialAssignment && targetTier === entitlements?.plan_tier;

  const parsedDelta = Number(deltaInput);
  const validDelta = Number.isInteger(parsedDelta) && parsedDelta >= 1 && parsedDelta <= 0xffffffff;
  const ru = locale === "ru";
  function usage(used: number, limit: number) {
    if (!Number.isSafeInteger(used) || used < 0) return ru ? "Нет данных" : "Unknown";
    const status = used > limit
      ? (ru ? "Сверх лимита" : "Over limit") + " +" + (used - limit)
      : used === limit ? (ru ? "Лимит исчерпан" : "Limit reached")
      : copy.remainingLabel + " " + (limit - used);
    return <>{used}<div style={{ fontSize: "0.8125rem" }}>{status}</div></>;
  }

  const plans = PORTAL_COPY[locale].plans;
  const metrics: Record<string, string> = { rules: copy.metricRules, resources: copy.metricResources, exports: copy.metricExports };
  const caps = new Map([
    ["read", ru ? "просмотр" : "viewing"], ["support", ru ? "поддержка" : "support"],
    ["export", ru ? "экспорт" : "export"], ["correction", ru ? "исправление данных" : "corrections"],
  ]);
  const preserved = entitlements?.downgrade_preserved_capabilities?.map(key => caps.get(key)).filter(Boolean);

  return (
    <section
      className={admin ? "r6-panel r6-stack s6-entitlements" : "card portal-card stack-md"}
      data-testid="plans-entitlements-panel"
      style={{ minWidth: 0, maxWidth: "100%", overflowWrap: "anywhere" }}
    >
      {entitlements && <div className="stack-xs">
        <h2 style={{ margin: 0, fontSize: "1.05rem" }} data-testid="plans-tier-badge">
          {ru ? "Тариф проекта" : "Project plan"} · {entitlements.plan_tier}
        </h2>
        <small>
          <span data-testid="plans-nobilling-notice">{plans.noBillingNotice}</span>{" "}
          <span data-testid="plans-nonadmin-notice">{plans.nonAdminNotice}</span>
        </small>
      </div>}
      {admin && entitlements && <>
        {!admin.change && <strong>{admin.project}</strong>}
        {!canManagePlan && <small className="r6-meta">{ru ? "Смена тарифа недоступна" : "Plan changes unavailable"}</small>}
        <div className="r4-tabs at-tabs">
          {(["usage","compare","change"] as const).map(key => key === "change" && !canManagePlan ? null :
            <button type="button" key={key} disabled={busy} aria-pressed={tab === key}
              onClick={() => { if (key !== tab) { onResetProof(); selectTab(key); } }}>
              {key === "usage" ? (ru ? "Расход" : "Usage") : key === "compare" ? (ru ? "Сравнить" : "Compare") :
                (ru ? "Сменить" : "Change")}
            </button>)}
        </div>
      </>}
      {(!admin || tab === "compare") && entitlements && <PlanComparison snapshot={entitlements} locale={locale} />}
      {usageVisible && entitlements ? (
        <div className="stack-xs">
          <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.usageHeading}</h3>
          <div
            className="protection-table-wrap"
            style={{ width: "100%", maxWidth: "100%", overflowX: "auto" }}
          >
            <table data-testid="plan-usage"
              style={{
                width: "100%",
                borderCollapse: "collapse",
                fontSize: "0.8125rem",
              }}
            >
              <thead>
                <tr>
                  <th style={{ textAlign: "left", padding: "6px", borderBottom: "1px solid var(--border-hairline, #CBD5E1)" }}>
                    {copy.colMetric}
                  </th>
                  <th style={{ textAlign: "right", padding: "6px", borderBottom: "1px solid var(--border-hairline, #CBD5E1)" }}>
                    {copy.colUsed}
                  </th>
                  <th style={{ textAlign: "right", padding: "6px", borderBottom: "1px solid var(--border-hairline, #CBD5E1)" }}>
                    {copy.colLimit}
                  </th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td style={{ padding: "6px" }}>{copy.metricRules}</td>
                  <td style={{ textAlign: "right", padding: "6px" }}>{usage(entitlements.rules_used, entitlements.limits.max_rules)}</td>
                  <td style={{ textAlign: "right", padding: "6px" }}>{entitlements.limits.max_rules}</td>
                </tr>
                <tr>
                  <td style={{ padding: "6px" }}>{copy.metricResources}</td>
                  <td style={{ textAlign: "right", padding: "6px" }}>{usage(entitlements.resources_used, entitlements.limits.max_resources)}</td>
                  <td style={{ textAlign: "right", padding: "6px" }}>{entitlements.limits.max_resources}</td>
                </tr>
                <tr>
                  <td style={{ padding: "6px" }}>{copy.metricExports}</td>
                  <td style={{ textAlign: "right", padding: "6px" }}>{usage(entitlements.exports_used, entitlements.limits.max_exports_per_day)}</td>
                  <td style={{ textAlign: "right", padding: "6px" }}>{entitlements.limits.max_exports_per_day}</td>
                </tr>
              </tbody>
            </table>
          </div>
          <details>
            <summary style={{ paddingBlock: 12 }}>{ru ? "Что изменится при понижении тарифа?" : "What happens on downgrade?"}</summary>
            {admin ? <p>{ru ? "Проверьте превышения до смены тарифа. Сохранность данных нельзя подтвердить по счётчикам."
              : "Review overages before changing plans. Usage counters cannot verify data retention."}</p> :
            <p>{entitlements.downgrade_preserved_data === true
              ? (ru ? "Данные сохранятся." : "Your data will be retained.")
              : (ru ? "Сохранность данных не подтверждена." : "Data retention is unconfirmed.")}{" "}
              {ru ? "Расход не обнулится. Если новый лимит исчерпан, операции сверх него будут недоступны."
                : "Usage does not reset. Operations above the new limit will be blocked."}</p>}
            {!!preserved?.length && <p>{ru ? "Останутся доступны" : "Still available"} · {preserved.join(", ")}</p>}
          </details>
        </div>
      ) : null}

      {usageVisible && personalQuota && <section className="stack-xs" data-testid="plans-personal-project-quota">
        <h3 style={{ margin: 0, fontSize: "0.95rem" }}>
          {ru ? "Ваш личный лимит проектов" : "Your personal project limit"}
        </h3>
        <p role="status" style={{ margin: 0 }}>
          {ru ? `Проекты, которыми вы владеете · ${personalQuota.used} из ${personalQuota.max}.`
            : `Projects you own · ${personalQuota.used} of ${personalQuota.max}.`}{" "}
          {personalQuota.used >= personalQuota.max
            ? (ru ? "Лимит исчерпан." : "Limit reached.")
            : (ru ? `Осталось мест: ${personalQuota.max - personalQuota.used}.`
              : `Remaining slots: ${personalQuota.max - personalQuota.used}.`)}
        </p>
      </section>}

      {usageVisible && canCheckQuota && entitlements && <section className="stack-sm">
        <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.quotaHeading}</h3>
        <small>{copy.quotaIdle}</small>
        <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
          <span className="field-label">{copy.quotaKindLabel}</span>
          <select
            className="field-select"
            data-testid="plans-quota-kind-select"
            value={quotaKind}
            disabled={busy}
            onChange={(e) => {
              const v = e.target.value;
              if (v === "rules" || v === "resources" || v === "exports") {
                setQuotaKind(v);
              }
            }}
            style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
          >
            <option value="rules">{copy.metricRules}</option>
            <option value="resources">{copy.metricResources}</option>
            <option value="exports">{copy.metricExports}</option>
          </select>
        </label>

        <label style={{ display: "flex", flexDirection: "column", gap: "4px" }}>
          <span className="field-label">{copy.deltaLabel}</span>
          <input
            type="number"
            className="field-input"
            min={1}
            value={deltaInput}
            disabled={busy}
            onChange={(e) => setDeltaInput(e.target.value)}
            style={{ width: "100%", maxWidth: "100%", minHeight: "44px" }}
          />
        </label>

        {!validDelta && <span role="alert">{ru ? "Введите целое число от 1 до 4294967295" : "Enter an integer from 1 to 4294967295"}</span>}

        <div style={{ display: "flex", flexWrap: "wrap", gap: "8px", alignItems: "center" }}>
          <button
            type="button"
            className="btn btn-primary touch-target"
            data-testid="plans-quota-check-btn"
            disabled={busy || !validDelta || !entitlements}
            onClick={() => onCheckQuota(quotaKind, parsedDelta)}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.checkQuotaBtn}
          </button>
        </div>

        {lastQuotaCheck && lastQuotaCheck.quota_kind === quotaKind && lastQuotaCheck.delta === parsedDelta &&
          <p role="status" data-testid="plans-quota-status">
            {"exceeded" in lastQuotaCheck ? <>
              {copy.quotaBlocked} · {metrics[quotaKind]} +{parsedDelta}.{" "}
              {quotaAdvice(lastQuotaCheck, entitlements, ru)}
            </> : <>
              {lastQuotaCheck.allowed ? copy.quotaAllowed : copy.quotaBlocked} · {metrics[quotaKind]} +{parsedDelta}
              {" · "}{lastQuotaCheck.used}/{lastQuotaCheck.limit} · {copy.remainingLabel} {lastQuotaCheck.remaining}
            </>}
          </p>}
      </section>}

      {(!admin || tab === "change") && canManagePlan && entitlements && (
        <section className="stack-sm" data-testid="test-plan-management">
          <h3>{initialAssignment
            ? (ru ? "Назначить тестовый тариф" : "Assign test plan")
            : (ru ? "Изменить тестовый тариф" : "Change test plan")}</h3>
          {!admin && <p>{ru ? "Тестовый проект" : "Test project"} · {entitlements.tenant_id}</p>}
          <label>{copy.targetTierLabel}
            <select className="field-select" data-testid="plans-target-tier-select" value={targetTier}
              disabled={busy} onChange={e => {
                onResetProof();
                setTargetTier(e.target.value as PlanTier);
              }}>
              {tiers.map(tier => <option key={tier} value={tier}>{tier}</option>)}
            </select>
          </label>
          <p>{entitlements.plan_tier} → {targetTier}</p>
          {admin && !unchanged && <p className="s6-step" role="status">{hasStepUpProof
            ? (ru ? "Шаг 2 из 2 · Проверьте проект и подтвердите изменение" : "Step 2 of 2 · Review the project and confirm the change")
            : (ru ? "Шаг 1 из 2 · Подтвердите личность для смены тарифа" : "Step 1 of 2 · Verify your identity to change the plan")}</p>}
          {admin && tiers.indexOf(targetTier) < tiers.findIndex(t => t === entitlements.plan_tier) &&
            <section className="s2-box" aria-live="polite">
              <strong>{ru ? "После понижения" : "After downgrade"}</strong>
              {([
                [copy.metricRules, entitlements.rules_used, catalog[targetTier].max_rules],
                [copy.metricResources, entitlements.resources_used, catalog[targetTier].max_resources],
                [copy.metricExports, entitlements.exports_used, catalog[targetTier].max_exports_per_day],
              ] as const).map(([name, used, cap]) =>
                <p key={name}>{name} · {Number.isSafeInteger(used) && used >= 0 ?
                  <>{used} / {cap}{used > cap && <strong> · {ru ? "Превышение" : "Over limit"} +{used-cap}</strong>}</>
                  : (ru ? "Нет данных" : "Unavailable")}</p>)}
              <small>{ru ? "Показаны стандартные лимиты тарифа. При исчерпании лимита новая операция недоступна. Сохранность данных требует проверки."
                : "Standard plan limits. New operations are blocked at capacity. Data retention requires verification."}</small>
            </section>}
          {admin && <details><summary>{ru ? "Пробный расчёт" : "Quota preview"}</summary>
            <QuotaPreview key={targetTier} snapshot={entitlements} tier={targetTier} locale={locale} />
          </details>}
          {!admin && <QuotaPreview key={JSON.stringify([entitlements.tenant_id, entitlements.version, targetTier])}
            snapshot={entitlements} tier={targetTier} locale={locale} />}
          {!admin && tiers.indexOf(targetTier) < tiers.findIndex(tier => tier === entitlements.plan_tier) && (
            <p>{ru ? "При понижении счётчики сохраняются. Если лимит исчерпан, новые операции по этой квоте блокируются."
              : "Downgrading keeps usage counters. Exhausted quotas block new operations."}</p>
          )}
          {unchanged && <p>{ru ? "Выберите другой тариф." : "Select a different plan."}</p>}
          <button type="button" className={admin && !hasStepUpProof ? "btn touch-target r6-primary" : "btn touch-target"} data-testid="plans-stepup-btn"
            disabled={busy || unchanged || hasStepUpProof} onClick={() => onMintPlanStepUp(targetTier)}>
            {ru ? "Подтвердить личность" : "Verify identity"}
          </button>
          <button type="button" className={admin && !hasStepUpProof ? "btn touch-target" : "btn btn-primary touch-target"} data-testid="plans-change-btn"
            disabled={busy || unchanged || !hasStepUpProof} onClick={() => onChangePlan(targetTier)}>
            {initialAssignment ? (ru ? "Назначить" : "Assign") : (ru ? "Изменить" : "Change")} · {targetTier}
          </button>
        </section>
      )}

      {usageVisible && auditLog.length > 0 && <details>
        <summary style={{ paddingBlock: 12 }}>{copy.auditHeading} ({auditLog.length})</summary>
        <p>{ru ? "Версия тарифа" : "Plan version"} · {entitlements?.version}</p>
        <ul data-testid="plans-audit-log">
          {auditLog.map(entry => <li key={entry.id} style={{ overflowWrap: "anywhere" }}>
            <time dateTime={entry.at}>{new Date(entry.at).toLocaleString(ru ? "ru-RU" : "en-GB")}</time>
            {" · "}{entry.command_id === "CR-19.plan.change.v1" ? (ru ? "Смена тарифа" : "Plan change")
              : entry.command_id === "CR-19.plan.quota.check.v1" ? (ru ? "Проверка лимита" : "Limit check")
              : (ru ? "Действие в проекте" : "Project activity")}
            {" · "}{entry.outcome_state === "OK" ? (ru ? "Выполнено" : "Completed")
              : (ru ? "Выполнение не подтверждено" : "Completion unconfirmed")}
            {entry.summary?.match(/^Plan changed (FREE|PRO|ENTERPRISE) -> (FREE|PRO|ENTERPRISE) /)?.slice(1).join(" → ")}
            <div><bdi>{entry.actor_id}</bdi> → <bdi>{entry.target_id}</bdi></div>
          </li>)}
        </ul>
      </details>}
    </section>
  );
}

export default PlansEntitlementsPanel;
