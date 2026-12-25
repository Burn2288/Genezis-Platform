//! DEV-36 Wave 2 (S8 ownership): Freemium Plans, Entitlements & Quotas
//! (`CR-03.entitlements.read.v1`, `CR-19.plan.quota.check.v1`, `CR-19.plan.change.v1`).
//!
//! Security & domain invariants:
//! - Freemium plan entitlements NEVER grant or alter admin/mod/OP authority
//!   (`entitlement_grants_admin_rights == false` everywhere).
//! - No billing or payment provider is wired (`billing_payments_enabled == false`;
//!   `FC-PLAN-PAYMENTS` remains `PROPOSED`).
//! - Downgrade (`PRO` / `ENTERPRISE` -> `FREE`) preserves all existing usage counters
//!   and tenant records (`downgrade_preserved_data == true`) and guarantees
//!   `["read", "support", "export", "correction"]` remain accessible.
//! - `CR-19.plan.quota.check.v1` enforces fail-closed `403 QUOTA_EXCEEDED` when
//!   `used + delta > limit`, stays strictly read-only when `consume == false`, and
//!   enforces idempotency when `consume == true`.
//! - `CR-19.plan.change.v1` requires explicit `PortalCapability::PortalPlanManage`,
//!   consumes a single-use intent-bound Step-Up proof via `consume_portal_step_up`
//!   BEFORE CAS/mutation, and enforces CAS `expected_version == plan.version`.
//! - Uses caller-supplied UTC `ctx.now_secs` only; strictly ASCII English;
//!   Rust 1.85.0 (edition 2024) clean (zero let-chains, zero reserved `gen` identifiers).

use super::{
    PortalContext, PortalOutcome, PortalSecurityReferencesInput, PortalWireScope, authz,
    check_idempotency, consume_portal_step_up, ensure_not_bootstrap, entitlement_snapshot_to_wire,
    push_audit_entry, record_commit_receipt, sha256_payload_hex, store_idempotency, wrap_ok,
    model::{
        MAX_PORTAL_TEXT_LEN, PlanTier, PortalCapability, PortalError, PortalState,
        TenantPlanRecord, is_valid_opaque_id,
    },
};
use crate::{
    authority::model::AuthorityState,
    core_ops::management_ops::ManagementOpsState,
    mfa::step_up::StepUpState,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CMD_PLAN_QUOTA_CHECK: &str = "CR-19.plan.quota.check.v1";
const CMD_PLAN_CHANGE: &str = "CR-19.plan.change.v1";

// ============================================================================
// Strict Wire Request Deserializers (`deny_unknown_fields`)
// ============================================================================

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct EntitlementsReadInput {}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EntitlementsReadRequest {
    request_id: String,
    scope: PortalWireScope,
    #[serde(default)]
    input: EntitlementsReadInput,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanQuotaCheckInput {
    quota_kind: String,
    delta: u32,
    #[serde(default)]
    consume: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanQuotaCheckRequest {
    request_id: String,
    scope: PortalWireScope,
    input: PlanQuotaCheckInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanChangeInput {
    target_plan: PlanTier,
    reason_code: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanChangeRequest {
    request_id: String,
    scope: PortalWireScope,
    input: PlanChangeInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum QuotaKind {
    Rules,
    Resources,
    Exports,
}

impl QuotaKind {
    fn parse(raw: &str) -> Result<Self, PortalError> {
        match raw {
            "rules" => Ok(Self::Rules),
            "resources" => Ok(Self::Resources),
            "exports" => Ok(Self::Exports),
            _ => Err(PortalError::invalid_request_field(
                "QUOTA_KIND_INVALID",
                "input.quota_kind",
                "FORMAT",
            )),
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::Rules => "rules",
            Self::Resources => "resources",
            Self::Exports => "exports",
        }
    }
}

fn preserved_downgrade_capabilities() -> Vec<String> {
    vec![
        "read".to_owned(),
        "support".to_owned(),
        "export".to_owned(),
        "correction".to_owned(),
    ]
}

fn validate_security_references(
    sec_refs: Option<&PortalSecurityReferencesInput>,
) -> Result<(), PortalError> {
    let Some(refs) = sec_refs else {
        return Ok(());
    };
    if let Some(ref pid) = refs.proof_id {
        if !is_valid_opaque_id(pid) {
            return Err(PortalError::invalid_request_field(
                "PROOF_ID_INVALID",
                "security_references.proof_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref jit) = refs.jit_id {
        if !is_valid_opaque_id(jit) {
            return Err(PortalError::invalid_request_field(
                "JIT_ID_INVALID",
                "security_references.jit_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref ids) = refs.approval_ids {
        if ids.is_empty() || ids.len() > 2 {
            return Err(PortalError::invalid_request_field(
                "APPROVAL_IDS_INVALID",
                "security_references.approval_ids",
                "RANGE",
            ));
        }
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for id in ids {
            if !is_valid_opaque_id(id) || !seen.insert(id.as_str()) {
                return Err(PortalError::invalid_request_field(
                    "APPROVAL_IDS_INVALID",
                    "security_references.approval_ids",
                    "FORMAT",
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn default_tenant_plan(tenant_id: &str, now_secs: i64) -> TenantPlanRecord {
    TenantPlanRecord {
        plan_id: format!("pol-{tenant_id}-plan"),
        tenant_id: tenant_id.to_owned(),
        tier: PlanTier::Free,
        rules_used: 0,
        resources_used: 0,
        exports_used: 0,
        entitlement_grants_admin_rights: false,
        billing_payments_enabled: false,
        downgrade_preserved_data: true,
        downgrade_preserved_capabilities: preserved_downgrade_capabilities(),
        last_change_reason: None,
        version: 1,
        updated_at_secs: now_secs,
    }
}

/// Compute under the FT create lock, after replay and before stage(). The caller
/// knows which staged IDs already have a native replacement. A project ceiling
/// must come from server policy, never from the resource allowance or the client.
#[derive(Clone, Copy, serde::Serialize)]
#[must_use]
pub(crate) struct FtProjectQuota {
    projects_used: u32,
    max_projects: Option<u32>,
    plan_tier: PlanTier,
    limits: super::model::PlanQuotaLimits,
}

pub(crate) fn ft_project_quota(
    authority: &AuthorityState,
    owner: &str,
    max_projects: Option<u32>,
    replaced: impl Fn(&str) -> bool,
) -> Result<FtProjectQuota, PortalError> {
    if !is_valid_opaque_id(owner) {
        return Err(PortalError::forbidden("INVALID_PROJECT_OWNER"));
    }
    let used = authority.projects.iter().filter(|(id, project)| {
        project.owner_subject_id == owner && !replaced(id)
    }).count();
    let plan_tier = PlanTier::Free;
    Ok(FtProjectQuota {
        projects_used: u32::try_from(used)
            .map_err(|_| PortalError::version_conflict("PROJECT_COUNT_OVERFLOW"))?,
        max_projects,
        plan_tier,
        limits: plan_tier.limits(),
    })
}

impl FtProjectQuota {
    pub(crate) fn check_create(&self) -> Result<(), PortalError> {
        if let Some(limit) = self.max_projects {
            if self.projects_used >= limit {
                return Err(PortalError::quota_exceeded(0, limit, self.projects_used));
            }
        }
        Ok(())
    }
}

/// Call only inside the new native FT tenant transaction before inserting
/// the authority project. Never materialize fallback plans for existing IDs.
pub(crate) fn init_new_ft_plan(
    portal: &mut PortalState,
    authority: &AuthorityState,
    id: &str,
    now: i64,
) -> Result<(), PortalError> {
    let plan = default_tenant_plan(id, now);
    if !is_valid_opaque_id(id) || !is_valid_opaque_id(&plan.plan_id)
        || authority.projects.contains_key(id) || portal.plans.contains_key(id)
        || portal.version == u64::MAX
    {
        return Err(PortalError::version_conflict("FT_PLAN_CONFLICT"));
    }
    portal.plans.insert(id.to_owned(), plan);
    portal.bump_version();
    Ok(())
}

fn sanitize_reason_code(raw: &str) -> Result<String, PortalError> {
    let trimmed = raw.trim();
    let len = trimmed.chars().count();
    if len == 0
        || len > MAX_PORTAL_TEXT_LEN
        || trimmed.chars().any(char::is_control)
        || trimmed.contains('<')
        || trimmed.contains('>')
    {
        return Err(PortalError::invalid_request_field(
            "REASON_CODE_INVALID",
            "input.reason_code",
            "FORMAT",
        ));
    }
    Ok(trimmed.to_owned())
}

// ============================================================================
// 1. `CR-03.entitlements.read.v1` (Read-Only Entitlements Snapshot)
// ============================================================================

/// `CR-03.entitlements.read.v1` handler (read-only, requires `PortalPlanRead`).
pub fn handle_entitlements_read(
    authority: &AuthorityState,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ensure_not_bootstrap(ctx)?;
    let req: EntitlementsReadRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| PortalError::invalid_request("INVALID_ENTITLEMENTS_READ_REQUEST"))?;
    let _ = &req.input;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(PortalError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    validate_security_references(req.security_references.as_ref())?;

    let (tenant_id, _resource_id) = req.scope.require_tenant_scope()?;
    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalPlanRead,
    )?;

    let snapshot = match portal.plans.get(&tenant_id) {
        Some(plan) => entitlement_snapshot_to_wire(plan),
        None => {
            let fallback = default_tenant_plan(&tenant_id, ctx.now_secs);
            entitlement_snapshot_to_wire(&fallback)
        }
    };

    Ok(PortalOutcome::read_only(wrap_ok(
        &req.request_id,
        snapshot,
        ctx.correlation_id,
    )))
}

// ============================================================================
// 2. `CR-19.plan.quota.check.v1` (Read-Only Probe or Idempotent Usage Consume)
// ============================================================================

/// `CR-19.plan.quota.check.v1` handler (requires `PortalPlanRead`; fail-closed `403 QUOTA_EXCEEDED`).
pub fn handle_plan_quota_check(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ensure_not_bootstrap(ctx)?;
    let req: PlanQuotaCheckRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| PortalError::invalid_request("INVALID_PLAN_QUOTA_CHECK_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(PortalError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    validate_security_references(req.security_references.as_ref())?;

    let quota_kind = QuotaKind::parse(&req.input.quota_kind)?;
    if req.input.delta < 1 {
        return Err(PortalError::invalid_request_field(
            "DELTA_MUST_BE_POSITIVE",
            "input.delta",
            "RANGE",
        ));
    }
    if let Some(ev) = req.expected_version {
        if ev < 1 {
            return Err(PortalError::invalid_request_field(
                "EXPECTED_VERSION_INVALID",
                "expected_version",
                "RANGE",
            ));
        }
    }
    if let Some(ref idem) = req.idempotency_key {
        if !is_valid_opaque_id(idem) {
            return Err(PortalError::invalid_request_field(
                "IDEMPOTENCY_KEY_INVALID",
                "idempotency_key",
                "FORMAT",
            ));
        }
    }

    let (tenant_id, _resource_id) = req.scope.require_tenant_scope()?;
    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalPlanRead,
    )?;

    // When `consume == false`, perform a strictly read-only check without mutating state.
    if !req.input.consume {
        let plan_snapshot = portal
            .plans
            .get(&tenant_id)
            .cloned()
            .unwrap_or_else(|| default_tenant_plan(&tenant_id, ctx.now_secs));
        let limits = plan_snapshot.tier.limits();
        let (used, limit) = match quota_kind {
            QuotaKind::Rules => (plan_snapshot.rules_used, limits.max_rules),
            QuotaKind::Resources => (plan_snapshot.resources_used, limits.max_resources),
            QuotaKind::Exports => (plan_snapshot.exports_used, limits.max_exports_per_day),
        };
        let remaining = limit.saturating_sub(used);
        let exceeds = match used.checked_add(req.input.delta) {
            Some(total) => total > limit,
            None => true,
        };
        if exceeds {
            return Err(PortalError::quota_exceeded(remaining, limit, used));
        }

        let result = json!({
            "plan_id": plan_snapshot.plan_id,
            "tenant_id": tenant_id,
            "plan_tier": plan_snapshot.tier.as_str(),
            "quota_kind": quota_kind.as_str(),
            "allowed": true,
            "consumed": false,
            "used": used,
            "limit": limit,
            "remaining": remaining,
            "entitlement_grants_admin_rights": false,
            "billing_payments_enabled": false,
            "version": plan_snapshot.version,
            "state_version": portal.version.max(1),
        });
        return Ok(PortalOutcome::read_only(wrap_ok(
            &req.request_id,
            result,
            ctx.correlation_id,
        )));
    }

    // Mutating consume path: requires valid idempotency_key.
    let idem_key = req
        .idempotency_key
        .as_deref()
        .or(ctx.idempotency_key)
        .filter(|k| is_valid_opaque_id(k))
        .ok_or_else(|| {
            PortalError::invalid_request_field(
                "IDEMPOTENCY_KEY_REQUIRED",
                "idempotency_key",
                "REQUIRED",
            )
        })?
        .to_owned();

    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "quota_kind": quota_kind.as_str(),
        "delta": req.input.delta,
        "consume": true,
        "expected_version": req.expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_PLAN_QUOTA_CHECK, &canonical_payload);
    if let Some(cached) = check_idempotency(
        portal,
        CMD_PLAN_QUOTA_CHECK,
        ctx.subject_id,
        &idem_key,
        &payload_sha256,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &req.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    let Some(plan_snapshot) = portal.plans.get(&tenant_id).cloned() else {
        return Err(PortalError::not_found("TENANT_PLAN_NOT_FOUND"));
    };
    let limits = plan_snapshot.tier.limits();
    let (used, limit) = match quota_kind {
        QuotaKind::Rules => (plan_snapshot.rules_used, limits.max_rules),
        QuotaKind::Resources => (plan_snapshot.resources_used, limits.max_resources),
        QuotaKind::Exports => (plan_snapshot.exports_used, limits.max_exports_per_day),
    };
    let remaining_before = limit.saturating_sub(used);
    let Some(new_used) = used.checked_add(req.input.delta) else {
        return Err(PortalError::quota_exceeded(remaining_before, limit, used));
    };
    if new_used > limit {
        return Err(PortalError::quota_exceeded(remaining_before, limit, used));
    }

    let Some(plan_mut) = portal.plans.get_mut(&tenant_id) else {
        return Err(PortalError::not_found("TENANT_PLAN_NOT_FOUND"));
    };
    match quota_kind {
        QuotaKind::Rules => plan_mut.rules_used = new_used,
        QuotaKind::Resources => plan_mut.resources_used = new_used,
        QuotaKind::Exports => plan_mut.exports_used = new_used,
    }
    plan_mut.entitlement_grants_admin_rights = false;
    plan_mut.billing_payments_enabled = false;
    plan_mut.version = plan_mut.version.saturating_add(1);
    plan_mut.updated_at_secs = ctx.now_secs;

    let plan_id = plan_mut.plan_id.clone();
    let plan_tier_str = plan_mut.tier.as_str();
    let new_plan_version = plan_mut.version;
    let remaining_after = limit.saturating_sub(new_used);
    let state_version = portal.bump_version();

    let _receipt = record_commit_receipt(
        portal,
        CMD_PLAN_QUOTA_CHECK,
        ctx,
        &tenant_id,
        &plan_id,
        new_plan_version,
    );
    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_PLAN_QUOTA_CHECK,
        &plan_id,
        "QUOTA_CONSUMED",
        false,
        format!(
            "Quota consumed kind={} delta={} used={}/{} tier={}",
            quota_kind.as_str(),
            req.input.delta,
            new_used,
            limit,
            plan_tier_str
        ),
    );

    let result = json!({
        "plan_id": plan_id,
        "tenant_id": tenant_id,
        "plan_tier": plan_tier_str,
        "quota_kind": quota_kind.as_str(),
        "allowed": true,
        "consumed": true,
        "used": new_used,
        "limit": limit,
        "remaining": remaining_after,
        "entitlement_grants_admin_rights": false,
        "billing_payments_enabled": false,
        "version": new_plan_version,
        "state_version": state_version,
    });

    store_idempotency(
        portal,
        CMD_PLAN_QUOTA_CHECK,
        ctx.subject_id,
        &idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// 3. `CR-19.plan.change.v1` (Step-Up Required, CAS Versioned Tier Transition)
// ============================================================================

/// `CR-19.plan.change.v1` handler (requires `PortalPlanManage` + single-use Step-Up + CAS).
pub fn handle_plan_change(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    handle_plan_change_with_ft_admission(authority, mgmt, step_up, portal, ctx, req_val, None)
}

/// Trusted dispatch only. Resolve the exact test tenant and ownership epoch
/// from current server policy on every request, never from request fields.
pub(crate) fn handle_plan_change_with_ft_admission(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
    admitted: Option<(&str, u64)>,
) -> Result<PortalOutcome, PortalError> {
    ensure_not_bootstrap(ctx)?;
    let req: PlanChangeRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| PortalError::invalid_request("INVALID_PLAN_CHANGE_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(PortalError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.idempotency_key) {
        return Err(PortalError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }
    if req.expected_version < 1 {
        return Err(PortalError::invalid_request_field(
            "EXPECTED_VERSION_INVALID",
            "expected_version",
            "RANGE",
        ));
    }
    let clean_reason = sanitize_reason_code(&req.input.reason_code)?;
    validate_security_references(req.security_references.as_ref())?;

    let (tenant_id, _resource_id) = req.scope.require_tenant_scope()?;
    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalPlanManage,
    )?;

    let card = matches!(clean_reason.as_str(), "TEST_CARD_ASSIGN" | "TEST_CARD_CHANGE");
    let test = card || matches!(clean_reason.as_str(), "TEST_PLAN_ASSIGN" | "TEST_PLAN_CHANGE");
    let ft = tenant_id.starts_with("ft-project-");
    if ft && test {
        let suffix = &tenant_id["ft-project-".len()..];
        let active = authority.projects.get(&tenant_id).is_some_and(|project| {
            project.id == tenant_id && project.ownership_epoch > 0
                && project.status == crate::authority::model::ProjectStatus::Active
                && admitted == Some((tenant_id.as_str(), project.ownership_epoch))
        });
        if !active || suffix.len() != 32
            || !suffix.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        {
            return Err(PortalError::forbidden("TEST_PLAN_ONLY"));
        }
        authz::require_session_portal_capability(
            authority, portal, ctx, &tenant_id, PortalCapability::PortalPlanRead,
        )?;
    }

    // Pre-mutation idempotency replay check (before consuming Step-Up proof).
    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "target_plan": req.input.target_plan.as_str(),
        "reason_code": clean_reason,
        "expected_version": req.expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_PLAN_CHANGE, &canonical_payload);
    if let Some(cached) = check_idempotency(
        portal,
        CMD_PLAN_CHANGE,
        ctx.subject_id,
        &req.idempotency_key,
        &payload_sha256,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &req.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    let Some(plan_snapshot) = portal.plans.get(&tenant_id).cloned() else {
        return Err(PortalError::not_found("TENANT_PLAN_NOT_FOUND"));
    };
    let plan_id = plan_snapshot.plan_id.clone();

    let target = if test {
        let ft_plan_id = format!("pol-{tenant_id}-plan");
        let fixture = match tenant_id.as_str() {
            _ if ft => ft_plan_id.as_str(),
            "proj-alpha" => super::model::SEED_PLAN_ALPHA_ID,
            "proj-beta" => super::model::SEED_PLAN_BETA_ID,
            _ => return Err(PortalError::forbidden("TEST_PLAN_ONLY")),
        };
        if plan_snapshot.tenant_id != tenant_id || plan_id != fixture
            || plan_snapshot.billing_payments_enabled || plan_snapshot.entitlement_grants_admin_rights
            || req.scope.resource_id.is_some() || req.scope.kind.as_deref() != Some("TENANT")
        {
            return Err(PortalError::forbidden("TEST_PLAN_ONLY"));
        }
        let intent = format!("{plan_id}-{clean_reason}-{}-v{}", req.input.target_plan.as_str(), req.expected_version);
        if card {
            // Resolve ownership at consumption, never from a client-provided user id.
            let project = authority.projects.get(&tenant_id)
                .filter(|p| p.id == tenant_id && !p.owner_subject_id.is_empty())
                .ok_or_else(|| PortalError::forbidden("TEST_PLAN_ONLY"))?;
            format!("{intent}-owner-{}", project.owner_subject_id)
        } else {
            intent
        }
    } else {
        plan_id.clone()
    };

    // Consume single-use Step-Up proof BEFORE CAS/mutation.
    let _step_up_ref = consume_portal_step_up(
        mgmt,
        step_up,
        req.security_references.as_ref(),
        ctx,
        &tenant_id,
        CMD_PLAN_CHANGE,
        Some(&target),
        test,
    )?;

    // Enforce optimistic concurrency CAS `expected_version == plan.version`.
    if plan_snapshot.version != req.expected_version {
        return Err(PortalError::version_conflict("PLAN_VERSION_CONFLICT"));
    }

    if test {
        let initial = plan_snapshot.last_change_reason.is_none() && plan_snapshot.tier == PlanTier::Free;
        if matches!(clean_reason.as_str(), "TEST_PLAN_ASSIGN" | "TEST_CARD_ASSIGN") != initial
            || (!initial && req.input.target_plan == plan_snapshot.tier)
            || plan_snapshot.version == u64::MAX
        {
            return Err(PortalError::version_conflict("TEST_PLAN_STATE_CONFLICT"));
        }
    }

    let previous_tier = plan_snapshot.tier;
    let target_tier = req.input.target_plan;

    let Some(plan_mut) = portal.plans.get_mut(&tenant_id) else {
        return Err(PortalError::not_found("TENANT_PLAN_NOT_FOUND"));
    };

    // Preserve ALL existing usage counters (`rules_used`, `resources_used`, `exports_used`)
    // and tenant data on downgrade; enforce strict non-admin / no-billing invariants.
    plan_mut.tier = target_tier;
    plan_mut.entitlement_grants_admin_rights = false;
    plan_mut.billing_payments_enabled = false;
    plan_mut.downgrade_preserved_data = true;
    plan_mut.downgrade_preserved_capabilities = preserved_downgrade_capabilities();
    plan_mut.last_change_reason = Some(clean_reason.clone());
    plan_mut.version = plan_mut.version.saturating_add(1);
    plan_mut.updated_at_secs = ctx.now_secs;

    let new_version = plan_mut.version;
    let entitlements_wire = entitlement_snapshot_to_wire(plan_mut);
    let limits = plan_mut.tier.limits();
    let rules_used = plan_mut.rules_used;
    let resources_used = plan_mut.resources_used;
    let exports_used = plan_mut.exports_used;
    let preserved_caps = plan_mut.downgrade_preserved_capabilities.clone();
    let updated_at = super::format_utc_rfc3339(plan_mut.updated_at_secs);
    let state_version = portal.bump_version();

    let _receipt = record_commit_receipt(
        portal,
        CMD_PLAN_CHANGE,
        ctx,
        &tenant_id,
        &plan_id,
        new_version,
    );
    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_PLAN_CHANGE,
        &plan_id,
        target_tier.as_str(),
        false,
        format!(
            "Plan changed {} -> {} (reason={}; downgrade_preserved_data=true; billing_payments_enabled=false)",
            previous_tier.as_str(),
            target_tier.as_str(),
            clean_reason
        ),
    );

    let result = json!({
        "plan_id": plan_id,
        "tenant_id": tenant_id,
        "previous_tier": previous_tier.as_str(),
        "plan_tier": target_tier.as_str(),
        "rules_used": rules_used,
        "resources_used": resources_used,
        "exports_used": exports_used,
        "limits": {
            "max_rules": limits.max_rules,
            "max_resources": limits.max_resources,
            "max_exports_per_day": limits.max_exports_per_day,
            "retention_days": limits.retention_days,
            "custom_spaces_enabled": limits.custom_spaces_enabled,
        },
        "downgrade_preserved_capabilities": preserved_caps,
        "entitlement_grants_admin_rights": false,
        "billing_payments_enabled": false,
        "downgrade_preserved_data": true,
        "last_change_reason": clean_reason,
        "version": new_version,
        "updated_at": updated_at,
        "state_version": state_version,
        "entitlements": entitlements_wire,
    });

    store_idempotency(
        portal,
        CMD_PLAN_CHANGE,
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// Unit Tests (`FC-PLAN-CATALOG`, Quotas, Step-Up Plan Change & Downgrade Safety)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        authority::model::{Membership, Project, ProjectStatus, Role, Status},
        core_ops::{
            management_ops::StepUpProofRecord,
            portal::model::{DEV36_SEED_TS_SECS, SEED_PLAN_ALPHA_ID},
        },
    };

    const NOW: i64 = DEV36_SEED_TS_SECS + 300;
    const OWNER_ID: &str = "subj-dev25-owner";
    const MOD_ID: &str = "subj-dev25-mod";
    const MEMBER_ID: &str = "subj-dev25-member";
    const FOREIGN_ID: &str = "subj-dev25-foreign";

    fn make_ctx(
        subject_id: &'static str,
        purpose: &'static str,
        now_secs: i64,
    ) -> PortalContext<'static> {
        PortalContext {
            subject_id,
            session_id: "sess-plans-test-1",
            session_purpose: purpose,
            session_expires_at_secs: now_secs + 3_600,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-plans-test-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    fn seeded() -> (
        AuthorityState,
        ManagementOpsState,
        StepUpState,
        PortalState,
    ) {
        let mut authority = AuthorityState::default();
        authority.projects.insert(
            "proj-alpha".to_owned(),
            Project {
                id: "proj-alpha".to_owned(),
                owner_subject_id: OWNER_ID.to_owned(),
                ownership_epoch: 1,
                version: 1,
                status: ProjectStatus::Active,
            },
        );
        authority.memberships.insert(
            "mem-alpha-member-plan".to_owned(),
            Membership {
                id: "mem-alpha-member-plan".to_owned(),
                project_id: "proj-alpha".to_owned(),
                subject_id: MEMBER_ID.to_owned(),
                role: Role::Member,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        let mgmt = ManagementOpsState::default();
        let step_up = StepUpState::default();
        let mut portal = PortalState::default();
        portal.seed_synthetic_dev36(DEV36_SEED_TS_SECS);
        (authority, mgmt, step_up, portal)
    }

    fn mint_step_up_proof(
        mgmt: &mut ManagementOpsState,
        proof_id: &str,
        subject_id: &str,
        tenant_id: &str,
        now_secs: i64,
    ) {
        mgmt.proofs.insert(
            proof_id.to_owned(),
            StepUpProofRecord {
                reference_id: proof_id.to_owned(),
                subject_id: subject_id.to_owned(),
                session_id: "sess-plans-test-1".to_owned(),
                scope_kind: "TENANT".to_owned(),
                tenant_id: Some(tenant_id.to_owned()),
                resource_id: None,
                intent_id: format!("intent-{proof_id}"),
                intent_command_id: Some(CMD_PLAN_CHANGE.to_owned()),
                intent_target_id: Some(SEED_PLAN_ALPHA_ID.to_owned()),
                challenge_id: format!("ch-{proof_id}"),
                factor_receipt_id: format!("fr-{proof_id}"),
                state: "ACTIVE".to_owned(),
                version: 1,
                created_at_secs: now_secs,
                expires_at_secs: now_secs + 600,
                approval_id: None,
            },
        );
    }

    #[test]
    fn ft_test_plan_requires_live_admission_and_existing_grants() {
        let (mut authority, mut mgmt, mut step_up, mut portal) = seeded();
        let id = "ft-project-0123456789abcdef0123456789abcdef";
        init_new_ft_plan(&mut portal, &authority, id, NOW).unwrap();
        let mut project = authority.projects["proj-alpha"].clone();
        project.id = id.into();
        authority.projects.insert(id.into(), project);
        let ctx = make_ctx(OWNER_ID, "STANDARD", NOW);
        // Reuse the synthetic manager's fixture permissions in the test only.
        let caps = portal.capabilities[&PortalState::cap_key("proj-alpha", OWNER_ID)].clone();
        portal.capabilities.insert(PortalState::cap_key(id, OWNER_ID), caps);
        for (proof, reason, tier, version) in [
            ("ft-assign", "TEST_PLAN_ASSIGN", "PRO", 1),
            ("ft-change", "TEST_CARD_CHANGE", "FREE", 2),
        ] {
            mint_step_up_proof(&mut mgmt, proof, OWNER_ID, id, NOW);
            let owner = if version == 2 { format!("-owner-{OWNER_ID}") } else { String::new() };
            mgmt.proofs.get_mut(proof).unwrap().intent_target_id =
                Some(format!("pol-{id}-plan-{reason}-{tier}-v{version}{owner}"));
            let req = json!({
                "request_id":format!("req-{proof}"), "scope":{"kind":"TENANT","tenant_id":id},
                "input":{"target_plan":tier,"reason_code":reason}, "expected_version":version,
                "idempotency_key":format!("idem-{proof}"), "security_references":{"proof_id":proof}
            });
            let before = portal.clone();
            for admission in [None, Some(("proj-alpha", 1)), Some((id, 2))] {
                let err = handle_plan_change_with_ft_admission(
                    &authority, &mut mgmt, &mut step_up, &mut portal, &ctx, &req, admission,
                ).unwrap_err();
                assert_eq!(err.status, 403);
                assert_eq!(portal, before);
            }
            let mut denied = portal.clone();
            denied.capabilities.get_mut(&PortalState::cap_key(id, OWNER_ID)).unwrap()
                .remove(&PortalCapability::PortalPlanManage);
            assert_eq!(handle_plan_change_with_ft_admission(
                &authority, &mut mgmt, &mut step_up, &mut denied, &ctx, &req, Some((id, 1)),
            ).unwrap_err().status, 403);
            assert!(handle_plan_change_with_ft_admission(
                &authority, &mut mgmt, &mut step_up, &mut portal, &ctx, &req, Some((id, 1)),
            ).unwrap().mutated);
            assert_eq!(portal.plans[id].tier.as_str(), tier);
        }
    }

    #[test]
    fn ft_new_project_quota_and_plan_are_create_only() {
        let (authority, _, _, mut portal) = seeded();
        let before = portal.clone();
        let quota = ft_project_quota(&authority, OWNER_ID, Some(1), |_| false).unwrap();
        assert_eq!(quota.check_create().unwrap_err().code, "QUOTA_EXCEEDED");
        ft_project_quota(&authority, MOD_ID, Some(1), |_| false).unwrap().check_create().unwrap();
        ft_project_quota(&authority, OWNER_ID, Some(1), |id| id == "proj-alpha")
            .unwrap().check_create().unwrap();
        assert!(init_new_ft_plan(&mut portal, &authority, "proj-alpha", NOW).is_err());
        assert_eq!(portal, before);
        let id = "ft-new-native";
        init_new_ft_plan(&mut portal, &authority, id, NOW).unwrap();
        let plan = &portal.plans[id];
        assert_eq!(plan.tier.limits(), quota.limits);
        assert_eq!(plan, &default_tenant_plan(id, NOW));
        let after = portal.clone();
        assert!(init_new_ft_plan(&mut portal, &authority, id, NOW + 1).is_err());
        assert_eq!(portal, after);
        assert_eq!(portal.plans["proj-alpha"], before.plans["proj-alpha"]);
    }

    #[test]
    fn card_plan_requires_proof_for_current_owner() {
        let (authority, mut mgmt, mut step_up, mut portal) = seeded();
        let ctx = make_ctx(OWNER_ID, "STANDARD", NOW);
        for (id, owner, reason, tier, version) in [
            ("wrong-owner", "subj-other", "TEST_CARD_ASSIGN", "PRO", 1),
            ("assign-card", OWNER_ID, "TEST_CARD_ASSIGN", "PRO", 1),
            ("change-card", OWNER_ID, "TEST_CARD_CHANGE", "FREE", 2),
        ] {
            mint_step_up_proof(&mut mgmt, id, OWNER_ID, "proj-alpha", NOW);
            mgmt.proofs.get_mut(id).unwrap().intent_target_id = Some(format!(
                "{SEED_PLAN_ALPHA_ID}-{reason}-{tier}-v{version}-owner-{owner}"
            ));
            let req = json!({
                "request_id":format!("req-{id}"), "scope":{"kind":"TENANT","tenant_id":"proj-alpha"},
                "input":{"target_plan":tier,"reason_code":reason}, "expected_version":version,
                "idempotency_key":format!("idem-{id}"), "security_references":{"proof_id":id}
            });
            let before = portal.plans["proj-alpha"].clone();
            let result = handle_plan_change(&authority, &mut mgmt, &mut step_up, &mut portal, &ctx, &req);
            if owner != OWNER_ID {
                assert_eq!(result.unwrap_err().status, 403);
                assert_eq!(portal.plans["proj-alpha"], before);
            } else {
                assert!(result.unwrap().mutated);
                assert_eq!(portal.plans["proj-alpha"].tier.as_str(), tier);
                assert_eq!(portal.plans["proj-alpha"].version, version + 1);
            }
        }
    }

    #[test]
    fn test_plan_assignment_and_change_are_bound_to_the_selected_tier() {
        let (authority, mut mgmt, mut step_up, mut portal) = seeded();
        let ctx = make_ctx(OWNER_ID, "STANDARD", NOW);
        let request = |proof: &str, reason: &str, tier: &str, version: u64| json!({
            "request_id":format!("req-{proof}"), "scope":{"kind":"TENANT","tenant_id":"proj-alpha"},
            "input":{"target_plan":tier,"reason_code":reason}, "expected_version":version,
            "idempotency_key":format!("idem-{proof}"), "security_references":{"proof_id":proof}
        });
        let assign = request("assign", "TEST_PLAN_ASSIGN", "PRO", 1);
        assert!(handle_plan_change(&authority, &mut mgmt, &mut step_up, &mut portal, &ctx, &assign).is_err());
        for (proof, reason, tier, version) in [
            ("assign", "TEST_PLAN_ASSIGN", "PRO", 1),
            ("change", "TEST_PLAN_CHANGE", "FREE", 2),
        ] {
            mint_step_up_proof(&mut mgmt, proof, OWNER_ID, "proj-alpha", NOW);
            mgmt.proofs.get_mut(proof).unwrap().intent_target_id =
                Some(format!("{SEED_PLAN_ALPHA_ID}-{reason}-{tier}-v{version}"));
            let wrong = request(proof, reason, "ENTERPRISE", version);
            let req = request(proof, reason, tier, version);
            if tier == "FREE" {
                let plan = portal.plans.get_mut("proj-alpha").unwrap();
                let free = PlanTier::Free.limits();
                plan.rules_used = free.max_rules + 1;
                plan.resources_used = free.max_resources + 1;
                plan.exports_used = free.max_exports_per_day + 1;
            }
            let before = portal.plans["proj-alpha"].clone();
            assert!(handle_plan_change(&authority, &mut mgmt, &mut step_up, &mut portal, &ctx, &wrong).is_err());
            assert_eq!(portal.plans["proj-alpha"], before);
            let mut billed = portal.clone();
            billed.plans.get_mut("proj-alpha").unwrap().billing_payments_enabled = true;
            assert_eq!(handle_plan_change(&authority, &mut mgmt, &mut step_up, &mut billed, &ctx, &req)
                .unwrap_err().status, 403);
            let changed = handle_plan_change(&authority, &mut mgmt, &mut step_up, &mut portal, &ctx, &req).unwrap();
            assert!(changed.mutated);
            assert_eq!(changed.envelope["result"]["plan_tier"], tier);
            assert_eq!(portal.plans["proj-alpha"].version, version + 1);
            let after = &portal.plans["proj-alpha"];
            assert_eq!(after.rules_used, before.rules_used);
            assert_eq!(after.exports_used, before.exports_used);
            assert!(after.downgrade_preserved_data);
            assert_eq!(after.downgrade_preserved_capabilities, before.downgrade_preserved_capabilities);
            assert_eq!(portal.plans["proj-alpha"].resources_used, before.resources_used);
            assert!(!handle_plan_change(&authority, &mut mgmt, &mut step_up, &mut portal, &ctx, &req).unwrap().mutated);
        }
    }

    #[test]
    fn entitlements_read_and_quota_check_enforce_limits_and_never_grant_admin_rights() {
        let (authority, _, _, mut portal) = seeded();
        let member_ctx = make_ctx(MEMBER_ID, "STANDARD", NOW);
        let foreign_ctx = make_ctx(FOREIGN_ID, "STANDARD", NOW);

        // 1. Read-only entitlements read works for member holding PortalPlanRead.
        let read_req = json!({
            "request_id": "req-ent-read-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {}
        });
        let read_out = handle_entitlements_read(&authority, &portal, &member_ctx, &read_req)
            .expect("entitlements read ok");
        assert!(!read_out.mutated);
        let res = &read_out.envelope["result"];
        assert_eq!(res["plan_tier"], "FREE");
        assert_eq!(res["entitlement_grants_admin_rights"], false);
        assert_eq!(res["billing_payments_enabled"], false);
        assert_eq!(res["downgrade_preserved_data"], true);
        assert_eq!(
            res["downgrade_preserved_capabilities"],
            json!(["read", "support", "export", "correction"])
        );
        assert_eq!(res["limits"]["max_rules"], 2);

        // Foreign tenant -> 404.
        let ferr = handle_entitlements_read(&authority, &portal, &foreign_ctx, &read_req)
            .expect_err("foreign 404");
        assert_eq!(ferr.status, 404);

        // 2. Read-only quota check (`consume: false`) does NOT mutate state.
        let before_snapshot = portal.clone();
        let probe_req = json!({
            "request_id": "req-q-probe-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "quota_kind": "rules", "delta": 2, "consume": false }
        });
        let probe_out = handle_plan_quota_check(&authority, &mut portal, &member_ctx, &probe_req)
            .expect("probe within limit ok");
        assert!(!probe_out.mutated);
        assert_eq!(probe_out.envelope["result"]["allowed"], true);
        assert_eq!(probe_out.envelope["result"]["used"], 0);
        assert_eq!(probe_out.envelope["result"]["limit"], 2);
        assert_eq!(probe_out.envelope["result"]["remaining"], 2);
        assert_eq!(
            probe_out.envelope["result"]["entitlement_grants_admin_rights"],
            false
        );
        assert_eq!(portal, before_snapshot);

        // 3. Consume 2 rules on FREE plan (`max_rules = 2`), then 3rd fails with 403 QUOTA_EXCEEDED.
        let consume_req = json!({
            "request_id": "req-q-consume-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "quota_kind": "rules", "delta": 2, "consume": true },
            "idempotency_key": "idem-consume-1",
            "expected_version": 1
        });
        let caps_before = portal.capabilities.clone();
        let consume_out =
            handle_plan_quota_check(&authority, &mut portal, &member_ctx, &consume_req)
                .expect("consume 2 rules ok");
        assert!(consume_out.mutated);
        assert_eq!(consume_out.envelope["result"]["used"], 2);
        assert_eq!(consume_out.envelope["result"]["remaining"], 0);
        assert_eq!(portal.plans["proj-alpha"].rules_used, 2);
        assert_eq!(portal.plans["proj-alpha"].version, 2);
        assert_eq!(
            portal.capabilities, caps_before,
            "quota check must NEVER alter admin/mod/member capabilities"
        );

        // Replay with same idempotency key returns cached read-only result.
        let replay_out =
            handle_plan_quota_check(&authority, &mut portal, &member_ctx, &consume_req)
                .expect("idempotent replay ok");
        assert!(!replay_out.mutated);
        assert_eq!(portal.plans["proj-alpha"].rules_used, 2);

        // Next rule exceeds FREE limit -> 403 QUOTA_EXCEEDED.
        let exceed_req = json!({
            "request_id": "req-q-exceed-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "quota_kind": "rules", "delta": 1, "consume": true },
            "idempotency_key": "idem-exceed-1",
            "expected_version": 2
        });
        let exceed_err =
            handle_plan_quota_check(&authority, &mut portal, &member_ctx, &exceed_req)
                .expect_err("quota exceeded must fail closed");
        assert_eq!(exceed_err.status, 403);
        assert_eq!(exceed_err.code, "QUOTA_EXCEEDED");
        assert_eq!(exceed_err.detail_code, "QUOTA_EXCEEDED");

        // Invalid quota_kind & delta=0 -> 400 INVALID_REQUEST.
        let bad_kind = json!({
            "request_id": "req-q-bad-kind",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "quota_kind": "invalid", "delta": 1, "consume": false }
        });
        assert_eq!(
            handle_plan_quota_check(&authority, &mut portal, &member_ctx, &bad_kind)
                .expect_err("invalid kind 400")
                .status,
            400
        );
        let bad_delta = json!({
            "request_id": "req-q-bad-delta",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "quota_kind": "rules", "delta": 0, "consume": false }
        });
        assert_eq!(
            handle_plan_quota_check(&authority, &mut portal, &member_ctx, &bad_delta)
                .expect_err("delta 0 -> 400")
                .status,
            400
        );
    }

    #[test]
    fn plan_change_requires_step_up_cas_restores_quota_on_upgrade_and_preserves_data_on_downgrade()
    {
        let (authority, mut mgmt, mut step_up, mut portal) = seeded();
        let owner_ctx = make_ctx(OWNER_ID, "STANDARD", NOW);
        let mod_ctx = make_ctx(MOD_ID, "STANDARD", NOW);

        // Pre-fill FREE rules quota (`rules_used = 2`, version becomes 2).
        let consume_req = json!({
            "request_id": "req-fill-free",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "quota_kind": "rules", "delta": 2, "consume": true },
            "idempotency_key": "idem-fill-free",
            "expected_version": 1
        });
        handle_plan_quota_check(&authority, &mut portal, &owner_ctx, &consume_req)
            .expect("fill free quota");

        // 1. Moderator lacks PortalPlanManage -> 403 FORBIDDEN.
        let mod_req = json!({
            "request_id": "req-chg-mod",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "target_plan": "PRO", "reason_code": "UPGRADE_TEST" },
            "idempotency_key": "idem-chg-mod",
            "expected_version": 2
        });
        assert_eq!(
            handle_plan_change(
                &authority,
                &mut mgmt,
                &mut step_up,
                &mut portal,
                &mod_ctx,
                &mod_req
            )
            .expect_err("mod cannot change plan")
            .status,
            403
        );

        // 2. Owner without Step-Up proof -> 403.
        let no_proof_req = json!({
            "request_id": "req-chg-noproof",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "target_plan": "PRO", "reason_code": "UPGRADE_NO_PROOF" },
            "idempotency_key": "idem-chg-noproof",
            "expected_version": 2
        });
        assert_eq!(
            handle_plan_change(
                &authority,
                &mut mgmt,
                &mut step_up,
                &mut portal,
                &owner_ctx,
                &no_proof_req
            )
            .expect_err("missing step-up must fail 403")
            .status,
            403
        );

        // 3. Stale expected_version with valid proof consumes proof and returns 409 VERSION_CONFLICT.
        mint_step_up_proof(&mut mgmt, "proof-stale-1", OWNER_ID, "proj-alpha", NOW);
        let stale_req = json!({
            "request_id": "req-chg-stale",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "target_plan": "PRO", "reason_code": "STALE_CAS" },
            "idempotency_key": "idem-chg-stale",
            "expected_version": 1,
            "security_references": { "proof_id": "proof-stale-1" }
        });
        let stale_err = handle_plan_change(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut portal,
            &owner_ctx,
            &stale_req,
        )
        .expect_err("stale CAS must return 409");
        assert_eq!(stale_err.status, 409);
        assert_eq!(stale_err.code, "VERSION_CONFLICT");

        // Replaying the already-consumed proof fails with 409.
        let replay_proof_req = json!({
            "request_id": "req-chg-replay-proof",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "target_plan": "PRO", "reason_code": "REPLAY_PROOF" },
            "idempotency_key": "idem-chg-replay-proof",
            "expected_version": 2,
            "security_references": { "proof_id": "proof-stale-1" }
        });
        assert_eq!(
            handle_plan_change(
                &authority,
                &mut mgmt,
                &mut step_up,
                &mut portal,
                &owner_ctx,
                &replay_proof_req
            )
            .expect_err("consumed proof replay must fail")
            .status,
            409
        );

        // 4. Upgrade FREE -> PRO with fresh Step-Up proof restores rules quota immediately (`max_rules=20`).
        mint_step_up_proof(&mut mgmt, "proof-up-1", OWNER_ID, "proj-alpha", NOW);
        let up_req = json!({
            "request_id": "req-chg-up",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "target_plan": "PRO", "reason_code": "UPGRADE_TO_PRO" },
            "idempotency_key": "idem-chg-up",
            "expected_version": 2,
            "security_references": { "proof_id": "proof-up-1" }
        });
        let up_out = handle_plan_change(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut portal,
            &owner_ctx,
            &up_req,
        )
        .expect("upgrade to PRO ok");
        assert!(up_out.mutated);
        assert_eq!(up_out.envelope["result"]["plan_tier"], "PRO");
        assert_eq!(up_out.envelope["result"]["version"], 3);
        assert_eq!(up_out.envelope["result"]["limits"]["max_rules"], 20);
        assert_eq!(up_out.envelope["result"]["billing_payments_enabled"], false);
        assert_eq!(
            up_out.envelope["result"]["entitlement_grants_admin_rights"],
            false
        );

        // Consume 3 more rules on PRO (`rules_used = 5`, version becomes 4).
        let consume_pro_req = json!({
            "request_id": "req-pro-rules",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "quota_kind": "rules", "delta": 3, "consume": true },
            "idempotency_key": "idem-pro-rules",
            "expected_version": 3
        });
        let pro_q = handle_plan_quota_check(&authority, &mut portal, &owner_ctx, &consume_pro_req)
            .expect("PRO allows rules beyond FREE limit");
        assert_eq!(pro_q.envelope["result"]["used"], 5);
        assert_eq!(pro_q.envelope["result"]["remaining"], 15);

        // 5. Downgrade PRO -> FREE preserves existing `rules_used == 5` and data/capabilities.
        mint_step_up_proof(&mut mgmt, "proof-down-1", OWNER_ID, "proj-alpha", NOW);
        let down_req = json!({
            "request_id": "req-chg-down",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "target_plan": "FREE", "reason_code": "DOWNGRADE_TO_FREE" },
            "idempotency_key": "idem-chg-down",
            "expected_version": 4,
            "security_references": { "proof_id": "proof-down-1" }
        });
        let down_out = handle_plan_change(
            &authority,
            &mut mgmt,
            &mut step_up,
            &mut portal,
            &owner_ctx,
            &down_req,
        )
        .expect("downgrade to FREE ok");
        let down_res = &down_out.envelope["result"];
        assert_eq!(down_res["plan_tier"], "FREE");
        assert_eq!(down_res["rules_used"], 5, "downgrade MUST preserve existing usage");
        assert_eq!(down_res["downgrade_preserved_data"], true);
        assert_eq!(
            down_res["downgrade_preserved_capabilities"],
            json!(["read", "support", "export", "correction"])
        );
        assert_eq!(down_res["entitlement_grants_admin_rights"], false);
        assert_eq!(down_res["billing_payments_enabled"], false);
    }
}
