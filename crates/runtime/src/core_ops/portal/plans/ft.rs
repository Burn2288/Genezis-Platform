//! FT quota decisions are read-only and never substitute for authorization.
use super::{PortalError, TenantPlanRecord, default_tenant_plan, entitlement_snapshot_to_wire};
use crate::{
    core_ops::{portal::model::PlanQuotaLimits, rule_editor::model::RuleRecord},
    mfa::MfaState,
};
use serde_json::{Value, json};

fn published(rule: &RuleRecord, tenant: &str) -> bool {
    // Saving a new draft leaves the previously published version live.
    rule.tenant_id == tenant && rule.published_version.is_some()
}

fn effective(
    state: &MfaState,
    tenant: &str,
    now: i64,
) -> Result<(TenantPlanRecord, PlanQuotaLimits), PortalError> {
    let mut plan = state
        .portal
        .plans
        .get(tenant)
        .cloned()
        .unwrap_or_else(|| default_tenant_plan(tenant, now));
    if plan.tenant_id != tenant || !super::is_valid_opaque_id(tenant) {
        return Err(PortalError::forbidden("PLAN_SCOPE_MISMATCH"));
    }
    let limits = state
        .platform_settings
        .defaults
        .restrict(plan.tier.limits());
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
