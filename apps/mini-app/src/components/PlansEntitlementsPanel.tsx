import { useState } from "react";
import type { PlanTier } from "../api/portal";
import { StatusBadge, type StatusTone } from "./StatusBadge";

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
  readonly locale: "ru" | "en";
  readonly busy: boolean;
  readonly canManagePlan: boolean;
  readonly hasStepUpProof: boolean;
  readonly entitlements: EntitlementSnapshotView | null;
  readonly lastQuotaCheck: QuotaCheckView | null;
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

interface PlansEntitlementsCopy {
  readonly heading: string;
  readonly subtitle: string;
  readonly nonBillingNote: string;
  readonly noAdminBadge: string;
  readonly noBillingBadge: string;
  readonly downgradeSafeBadge: string;
  readonly tierUnknown: string;
  readonly usageHeading: string;
  readonly colMetric: string;
  readonly colUsed: string;
  readonly colLimit: string;
  readonly metricRules: string;
  readonly metricResources: string;
  readonly metricExports: string;
  readonly retentionLabel: string;
  readonly preservedCapsLabel: string;
  readonly quotaHeading: string;
  readonly quotaKindLabel: string;
  readonly quotaRules: string;
  readonly quotaResources: string;
  readonly quotaExports: string;
  readonly deltaLabel: string;
  readonly checkQuotaBtn: string;
  readonly quotaIdle: string;
  readonly quotaAllowed: string;
  readonly quotaBlocked: string;
  readonly remainingLabel: string;
  readonly changeHeading: string;
  readonly targetTierLabel: string;
  readonly reasonLabel: string;
  readonly stepUpBtn: string;
  readonly stepUpReady: string;
  readonly stepUpMissing: string;
  readonly changeBtn: string;
  readonly manageRestrictedHint: string;
  readonly auditHeading: string;
  readonly auditEmpty: string;
}

const COPY: Record<"ru" | "en", PlansEntitlementsCopy> = {
  ru: {
    heading: "Тарифный план, лимиты и квоты",
    subtitle:
      "Проверка квот с отказом по умолчанию (403 QUOTA_EXCEEDED), смена тарифа по Step-Up и сохранение данных при понижении.",
    nonBillingNote:
      "Биллинг и оплата отключены (FC-PLAN-PAYMENTS PROPOSED). Тариф никогда не выдаёт права администратора или модератора.",
    noAdminBadge: "Без прав администратора",
    noBillingBadge: "Без оплаты / биллинга",
    downgradeSafeBadge: "Данные сохраняются при понижении",
    tierUnknown: "Тариф не загружен",
    usageHeading: "Использование и лимиты",
    colMetric: "Квота",
    colUsed: "Использовано",
    colLimit: "Лимит",
    metricRules: "Правила",
    metricResources: "Ресурсы",
    metricExports: "Экспорты / день",
    retentionLabel: "Хранение (дней)",
    preservedCapsLabel: "Сохраняемые права при понижении",
    quotaHeading: "Проверка без списания",
    quotaKindLabel: "Тип квоты",
    quotaRules: "Правила (rules)",
    quotaResources: "Ресурсы (resources)",
    quotaExports: "Экспорты (exports)",
    deltaLabel: "Запрашиваемый объём (delta)",
    checkQuotaBtn: "Проверить квоту",
    quotaIdle: "Проверка квоты ещё не выполнялась.",
    quotaAllowed: "ДОПУЩЕНО",
    quotaBlocked: "ПРЕВЫШЕНО",
    remainingLabel: "остаток",
    changeHeading: "Смена тарифа (Step-Up + CAS)",
    targetTierLabel: "Целевой тариф",
    reasonLabel: "Код причины смены",
    stepUpBtn: "Подтвердить Step-Up для смены тарифа",
    stepUpReady: "Step-Up подтверждён",
    stepUpMissing: "Требуется Step-Up",
    changeBtn: "Применить тариф",
    manageRestrictedHint: "Смена тарифа требует права portal.plan.manage.",
    auditHeading: "Журнал аудита портала",
    auditEmpty: "Записей аудита пока нет.",
  },
  en: {
    heading: "Freemium Plans, Entitlements & Quotas",
    subtitle:
      "Fail-closed quota enforcement (403 QUOTA_EXCEEDED), Step-Up plan transitions, and downgrade data preservation.",
    nonBillingNote:
      "Billing and payments are disabled (FC-PLAN-PAYMENTS PROPOSED). Plan entitlements never grant admin or moderator rights.",
    noAdminBadge: "No admin escalation",
    noBillingBadge: "Billing disabled",
    downgradeSafeBadge: "Downgrade preserves data",
    tierUnknown: "Plan not loaded",
    usageHeading: "Usage & Quota Limits",
    colMetric: "Quota",
    colUsed: "Used",
    colLimit: "Limit",
    metricRules: "Rules",
    metricResources: "Resources",
    metricExports: "Exports / day",
    retentionLabel: "Retention (days)",
    preservedCapsLabel: "Downgrade-preserved capabilities",
    quotaHeading: "Check without consuming quota",
    quotaKindLabel: "Quota kind",
    quotaRules: "Rules (rules)",
    quotaResources: "Resources (resources)",
    quotaExports: "Exports (exports)",
    deltaLabel: "Delta",
    checkQuotaBtn: "Check quota",
    quotaIdle: "No quota check executed yet.",
    quotaAllowed: "ALLOWED",
    quotaBlocked: "EXCEEDED",
    remainingLabel: "remaining",
    changeHeading: "Change Plan Tier (Step-Up + CAS)",
    targetTierLabel: "Target plan tier",
    reasonLabel: "Reason code",
    stepUpBtn: "Mint Step-Up for plan change",
    stepUpReady: "Step-Up ready",
    stepUpMissing: "Step-Up required",
    changeBtn: "Apply plan change",
    manageRestrictedHint: "Plan changes require portal.plan.manage capability.",
    auditHeading: "Portal Audit Log",
    auditEmpty: "No audit entries recorded yet.",
  },
};

// PlanTier::limits in crates/runtime/src/core_ops/portal/model.rs.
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
      <p style={{ margin: 0 }}>{ru ? "Тариф проекта" : "Project plan"} · <strong>{current}</strong></p>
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
        ? "Для сравнения показаны стандартные лимиты другого тарифа. Выбор здесь не меняет тариф проекта."
        : "The other plan shows its standard limits. Comparing plans does not change your project plan."}</small>
    </section>
  );
}

function tierTone(tier: string): StatusTone {
  const upper = tier.toUpperCase();
  if (upper === "ENTERPRISE") {
    return "ok";
  }
  if (upper === "PRO") {
    return "info";
  }
  return "neutral";
}

export function PlansEntitlementsPanel({
  locale,
  busy,
  canManagePlan,
  hasStepUpProof,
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

  const tierLabel = entitlements
    ? `${entitlements.plan_tier} (v${entitlements.version})`
    : copy.tierUnknown;

  return (
    <section
      className="card portal-card stack-md"
      data-testid="plans-entitlements-panel"
      style={{ minWidth: 0, maxWidth: "100%", overflowWrap: "anywhere" }}
    >
      <div className="stack-xs">
        <div
          style={{
            display: "flex",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: "8px",
          }}
        >
          <h2 style={{ margin: 0, fontSize: "1.05rem" }}>{copy.heading}</h2>
          <StatusBadge
            tone={entitlements ? tierTone(entitlements.plan_tier) : "neutral"}
            label={tierLabel}
            testId="plans-tier-badge"
            role="status"
          />
        </div>
        <p className="muted" style={{ margin: 0, fontSize: "0.875rem" }}>
          {copy.subtitle}
        </p>
        <p className="muted" style={{ margin: 0, fontSize: "0.8125rem" }}>
          {copy.nonBillingNote}
        </p>
        <div style={{ display: "flex", flexWrap: "wrap", gap: "6px" }}>
          <StatusBadge tone="ok" icon="✓" label={copy.noAdminBadge} />
          <StatusBadge tone="info" icon="i" label={copy.noBillingBadge} />
          {entitlements?.downgrade_preserved_data === true
            ? <StatusBadge tone="ok" icon="✓" label={copy.downgradeSafeBadge} />
            : <span>{ru ? "Сохранность данных при понижении не подтверждена" : "Data preservation on downgrade is unconfirmed"}</span>}
        </div>
      </div>

      {entitlements && <PlanComparison snapshot={entitlements} locale={locale} />}
      {entitlements ? (
        <div className="stack-xs">
          <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.usageHeading}</h3>
          <p className="muted">{ru ? "Лимит проектов недоступен в данных тарифа." : "Project limit unavailable in plan data."}</p>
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
          <p className="muted" style={{ margin: 0, fontSize: "0.8125rem" }}>
            {copy.retentionLabel}: <strong>{entitlements.limits.retention_days}</strong> ·{" "}
            {copy.preservedCapsLabel}:{" "}
            <code>{entitlements.downgrade_preserved_capabilities?.join(", ") || "—"}</code>
          </p>
        </div>
      ) : null}

      <div className="stack-sm">
        <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.quotaHeading}</h3>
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
            <option value="rules">{copy.quotaRules}</option>
            <option value="resources">{copy.quotaResources}</option>
            <option value="exports">{copy.quotaExports}</option>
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
            className="btn touch-target"
            data-testid="plans-quota-check-btn"
            disabled={busy || !validDelta || !entitlements}
            onClick={() => onCheckQuota(quotaKind, parsedDelta)}
            style={{ minHeight: "44px", minWidth: "44px" }}
          >
            {copy.checkQuotaBtn}
          </button>
        </div>

        <div
          data-testid="plans-quota-status"
          style={{
            padding: "8px 10px",
            borderRadius: "6px",
            border: "1px solid var(--border-hairline, #CBD5E1)",
            backgroundColor: "var(--bg-subtle, #F8FAFC)",
            fontSize: "0.8125rem",
          }}
        >
          {!lastQuotaCheck ? (
            <span className="muted">{copy.quotaIdle}</span>
          ) : (
            <div style={{ display: "flex", flexWrap: "wrap", gap: "8px", alignItems: "center" }}>
              <StatusBadge
                tone={lastQuotaCheck.allowed ? "ok" : "danger"}
                icon={lastQuotaCheck.allowed ? "✓" : "×"}
                label={lastQuotaCheck.allowed ? copy.quotaAllowed : copy.quotaBlocked}
              />
              <span>
                <code>{lastQuotaCheck.quota_kind} +{lastQuotaCheck.delta}</code>: {lastQuotaCheck.used}/
                {lastQuotaCheck.limit} ({copy.remainingLabel}: {lastQuotaCheck.remaining})
              </span>
            </div>
          )}
        </div>
      </div>

      {canManagePlan && entitlements && (
        <section className="stack-sm" data-testid="test-plan-management">
          <h3>{initialAssignment
            ? (ru ? "Назначить тестовый тариф" : "Assign test plan")
            : (ru ? "Изменить тестовый тариф" : "Change test plan")}</h3>
          <p>{ru ? "Тестовый проект" : "Test project"} · {entitlements.tenant_id}</p>
          <p>{ru ? "Платежи отключены. Тариф не меняет права доступа."
            : "Billing is disabled. Plan changes do not affect permissions."}</p>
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
          <QuotaPreview key={JSON.stringify([entitlements.tenant_id, entitlements.version, targetTier])}
            snapshot={entitlements} tier={targetTier} locale={locale} />
          {tiers.indexOf(targetTier) < tiers.findIndex(tier => tier === entitlements.plan_tier) && (
            <p>{ru ? "При понижении счётчики сохраняются. Если лимит исчерпан, новые операции по этой квоте блокируются."
              : "Downgrading keeps usage counters. Exhausted quotas block new operations."}</p>
          )}
          {unchanged && <p>{ru ? "Выберите другой тариф." : "Select a different plan."}</p>}
          <button type="button" className="btn touch-target" data-testid="plans-stepup-btn"
            disabled={busy || unchanged || hasStepUpProof} onClick={() => onMintPlanStepUp(targetTier)}>
            {ru ? "Подтвердить личность" : "Verify identity"}
          </button>
          <button type="button" className="btn btn-primary touch-target" data-testid="plans-change-btn"
            disabled={busy || unchanged || !hasStepUpProof} onClick={() => onChangePlan(targetTier)}>
            {initialAssignment ? (ru ? "Назначить" : "Assign") : (ru ? "Изменить" : "Change")} · {targetTier}
          </button>
        </section>
      )}

      <div className="stack-xs">
        <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.auditHeading}</h3>
        <ul
          data-testid="plans-audit-log"
          style={{
            listStyle: "none",
            padding: 0,
            margin: 0,
            display: "flex",
            flexDirection: "column",
            gap: "6px",
            fontSize: "0.8125rem",
          }}
        >
          {auditLog.length === 0 ? (
            <li className="muted">{copy.auditEmpty}</li>
          ) : (
            auditLog.map((entry) => (
              <li
                key={entry.id}
                style={{
                  padding: "8px 10px",
                  borderRadius: "6px",
                  border: "1px solid var(--border-hairline, #CBD5E1)",
                  minWidth: 0,
                  maxWidth: "100%",
                  overflowWrap: "anywhere",
                }}
              >
                <div style={{ display: "flex", flexWrap: "wrap", justifyContent: "space-between", gap: "4px" }}>
                  <code>{entry.command_id}</code>
                  <StatusBadge
                    tone={entry.outcome_state === "OK" ? "ok" : "info"}
                    label={entry.outcome_state}
                  />
                </div>
                <div className="muted" style={{ marginTop: "2px" }}>
                  {entry.actor_id} · <code>{entry.target_id}</code> · {entry.summary}
                </div>
              </li>
            ))
          )}
        </ul>
      </div>
    </section>
  );
}

export default PlansEntitlementsPanel;
