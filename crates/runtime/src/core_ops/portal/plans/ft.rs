//! FT quota decisions are read-only and never substitute for authorization.
use super::{PortalError, TenantPlanRecord, default_tenant_plan, entitlement_snapshot_to_wire};
use crate::{
    core_ops::{portal::model::PlanQuotaLimits, rule_editor::model::RuleRecord},
    mfa::MfaState,
};
use crate::{
    core_ops::{browser_session::platform_settings::PlatformDefaults, portal::model::PortalState},
    privacy::model::{PrivacyError, PrivacyScope, PrivacyState},
};
use serde_json::{Value, json};

fn published(rule: &RuleRecord, tenant: &str) -> bool {
    // Saving a new draft leaves the previously published version live.
    rule.tenant_id == tenant && rule.published_version.is_some()
}

fn scoped_plan(
    portal: &PortalState, defaults: &PlatformDefaults, tenant: &str, now: i64,
) -> Result<(TenantPlanRecord, PlanQuotaLimits), PortalError> {
    let plan = portal.plans.get(tenant).cloned()
        .unwrap_or_else(|| default_tenant_plan(tenant, now));
    if plan.tenant_id != tenant || !super::is_valid_opaque_id(tenant) {
        return Err(PortalError::forbidden("PLAN_SCOPE_MISMATCH"));
    }
    let limits = defaults.restrict(plan.tier.limits());
    Ok((plan, limits))
}

fn daily_exports(privacy: &PrivacyState, tenant: &str, now: i64) -> u32 {
    let utc_day = now.div_euclid(86_400);
    let count = privacy.export_jobs.values().filter(|job| {
        job.scope.tenant_id() == Some(tenant) && job.created_at.div_euclid(86_400) == utc_day
    }).count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

pub(crate) fn admit_export(
    portal: &PortalState, defaults: &PlatformDefaults, privacy: &PrivacyState,
    scope: &PrivacyScope, now: i64,
) -> Result<(), PrivacyError> {
    let tenant = scope.tenant_id().ok_or(PrivacyError::Forbidden)?;
    let (_, limits) = scoped_plan(portal, defaults, tenant, now)
        .map_err(|_| PrivacyError::Forbidden)?;
    if daily_exports(privacy, tenant, now) >= limits.max_exports_per_day {
        return Err(PrivacyError::ExportQuotaExceeded);
    }
    Ok(())
}

pub(super) fn effective(
    state: &MfaState,
    tenant: &str,
    now: i64,
) -> Result<(TenantPlanRecord, PlanQuotaLimits), PortalError> {
    let (mut plan, limits) = scoped_plan(&state.portal, &state.platform_settings.defaults, tenant, now)?;
    // Legacy exports_used has no quota date. Use durable job creation times
    // for FT only, regardless of build, issue or download state.
    plan.exports_used = daily_exports(&state.privacy, tenant, now);
    let rules = state
        .rule_editor
        .rules
        .values()
        .filter(|r| published(r, tenant))
        .count();
    // Registration allocates a slot at STAGED, before binding activation.
    let resources = state
        .authority
        .resources
        .values()
        .filter(|r| r.project_id == tenant)
        .count();
    // Portal counters may already represent these objects. Never sum both sources.
    plan.rules_used = plan
        .rules_used
        .max(u32::try_from(rules).unwrap_or(u32::MAX));
    plan.resources_used = plan
        .resources_used
        .max(u32::try_from(resources).unwrap_or(u32::MAX));
    Ok((plan, limits))
}

/// Only after checking PortalPlanRead for this tenant.
pub(crate) fn snapshot(state: &MfaState, tenant: &str, now: i64) -> Result<Value, PortalError> {
    let (plan, limits) = effective(state, tenant, now)?;
    let mut wire = entitlement_snapshot_to_wire(&plan);
    wire["limits"] = json!(limits);
    Ok(wire)
}

pub(crate) enum Growth<'a> {
    Publish(&'a str),
    RegisterResource,
}

/// Invoke under the same FT write lock after authorization and replay handling,
/// before inserting a resource or publishing/rolling back a rule. Never on disable.
pub(crate) fn check_growth(
    state: &MfaState,
    tenant: &str,
    now: i64,
    growth: Growth<'_>,
) -> Result<(), PortalError> {
    let (plan, limits) = effective(state, tenant, now)?;
    let (used, limit) = match growth {
        Growth::Publish(id) => {
            let rule = state
                .rule_editor
                .rules
                .get(id)
                .filter(|r| r.rule_id == id && r.tenant_id == tenant)
                .ok_or_else(|| PortalError::not_found("RULE_NOT_FOUND"))?;
            if !state.platform_settings.defaults.rules_enabled {
                return Err(PortalError::quota_exceeded(0, 0, plan.rules_used));
            }
            if published(rule, tenant) {
                return Ok(());
            }
            (plan.rules_used, limits.max_rules)
        }
        Growth::RegisterResource => (plan.resources_used, limits.max_resources),
    };
    if used >= limit {
        return Err(PortalError::quota_exceeded(0, limit, used));
    }
    Ok(())
}
