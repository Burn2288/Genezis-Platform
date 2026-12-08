# DEV-36 Stream 8 (`s8`) Report — Freemium Plans, Entitlements & Quotas (`portal/plans.rs`)

- **Level:** `FUNCTIONAL_TEST` (`audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST`, `production_ready=false`, `achieved_level=NONE`)
- **Branch:** `s8-dev36`
- **Base Commit (Wave 1):** `00de8c14fc68f937ac2b00ab738c3ac3b633d8f0`
- **Exclusive Owned Files Modified/Created:**
  1. `crates/runtime/src/core_ops/portal/plans.rs`
  2. `docs/development/DEV-36/stream-8/REPORT.md`

## Summary of Implementation

Implemented all 3 Freemium Plans, Entitlements & Quotas handlers in `crates/runtime/src/core_ops/portal/plans.rs`, preserving exact Wave 1 public signatures locked in `portal/mod.rs` and removing `#![allow(dead_code)]`:

1. **`handle_entitlements_read` (`CR-03.entitlements.read.v1`, read-only):**
   - Enforces `ensure_not_bootstrap`, `deny_unknown_fields`, `scope.require_tenant_scope()`, and `authz::require_session_portal_capability(..., PortalCapability::PortalPlanRead)` (`404` foreign tenant, `403` revoked/unauthorized).
   - Returns `entitlement_snapshot_to_wire(&plan)` (`entitlement_grants_admin_rights: false`, `billing_payments_enabled: false`, `downgrade_preserved_data: true`, `downgrade_preserved_capabilities: ["read", "support", "export", "correction"]`) as `PortalOutcome::read_only`.

2. **`handle_plan_quota_check` (`CR-19.plan.quota.check.v1`):**
   - Enforces `ensure_not_bootstrap`, `deny_unknown_fields`, `PortalCapability::PortalPlanRead`, `quota_kind` in `"rules" | "resources" | "exports"` (`400` on invalid), and `delta >= 1` (`400` on `0`).
   - Fails closed with `403 QUOTA_EXCEEDED` (`PortalError::quota_exceeded(remaining, limit, used)`) whenever `used + delta > limit`.
   - When `consume == false`, returns strictly read-only `PortalOutcome::read_only` without mutating `PortalState`.
   - When `consume == true` and within limit, enforces `idempotency_key` (`check_idempotency`/`store_idempotency`), increments the usage counter and `plan.version`, bumps `portal.version`, records commit receipt and audit entry, and returns `{ allowed: true, consumed: true, used, limit, remaining, entitlement_grants_admin_rights: false, billing_payments_enabled: false, ... }`. Never grants or modifies admin/mod/OP capabilities.

3. **`handle_plan_change` (`CR-19.plan.change.v1`, Step-Up required):**
   - Enforces `ensure_not_bootstrap`, `deny_unknown_fields`, `PortalCapability::PortalPlanManage` (`403` for mod/member, `404` for foreign tenant), and pre-mutation idempotency check.
   - Consumes single-use intent-bound Step-Up proof via `consume_portal_step_up(..., "CR-19.plan.change.v1", Some(&plan_id), false)` BEFORE CAS/mutation (`403` missing proof, `409` replayed proof).
   - Enforces CAS `expected_version == plan.version` (`409 VERSION_CONFLICT`), transitions `FREE | PRO | ENTERPRISE`, enforces `entitlement_grants_admin_rights = false`, `billing_payments_enabled = false`, `downgrade_preserved_data = true`, `downgrade_preserved_capabilities = ["read", "support", "export", "correction"]`, preserves all existing usage counters and tenant records on downgrade (`PRO -> FREE`), restores higher limits immediately on upgrade (`FREE -> PRO`), records commit receipt and audit entry, and persists idempotency.

4. **Inline Unit Tests Added (`plans::tests`):**
   - `entitlements_read_and_quota_check_enforce_limits_and_never_grant_admin_rights`
   - `plan_change_requires_step_up_cas_restores_quota_on_upgrade_and_preserves_data_on_downgrade`

## Verification

- Static verification in local Windows worktree (`cargo`/`rustc` not installed locally; full compilation and test execution run in Wave 3B / Linux CI):
  - Strictly owned files only (`plans.rs`, `stream-8/REPORT.md`).
  - LF-only (`0` CR), `0` tabs, `0` Cyrillic in `plans.rs`.
  - Rust 1.85.0 (edition 2024) checks: `0` let-chains, `0` `let gen` identifiers, `0` ambient clocks (`Utc::now()`/`Local::now()`/`SystemTime::now()`), `0` `#![allow(dead_code)]`, real lexer balanced delimiters `(0,0,0)`, all 3 public exports present.
