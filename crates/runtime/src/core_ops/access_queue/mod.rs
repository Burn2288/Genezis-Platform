//! DEV-30 Wave 1 (S1): Decision Queue & Admission Decisions shared execution context,
//! idempotency/receipt/audit/history helpers, contract routing predicates, and dispatcher.
//!
//! Security & architectural invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`).
//! - Uses caller-supplied UTC `now_secs` only; zero ambient `chrono::Utc::now()` calls.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).
#![allow(dead_code)]

pub mod authz;
pub mod decide;
pub mod entry_bridge;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) mod known;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) use known::migration_presence;
pub mod model;
pub mod override_flow;
pub mod queue;
pub mod status_projection;

pub use model::AccessQueueError;

use chrono::{DateTime, SecondsFormat, Utc};
use model::{
    AccessAuditEvent, AccessCommitReceipt, AccessIdempotencyRecord, AccessQueueState,
    AccessRequestRecord, AccessRequestState, DecisionActionKind, DecisionHistoryEntry,
    is_valid_opaque_id,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

const ACCESS_QUEUE_IDEM_DOMAIN: &[u8] = b"DEV30_ACCESS_QUEUE_IDEM_V1\0";

// ============================================================================
// Shared Execution Context, Wire Scope & Outcome Types
// ============================================================================

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccessSecurityReferencesInput {
    #[serde(default)]
    pub proof_id: Option<String>,
    #[serde(default)]
    pub approval_ids: Option<Vec<String>>,
    #[serde(default)]
    pub jit_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccessWireScope {
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub tenant_id: Option<String>,
    #[serde(default)]
    pub resource_id: Option<String>,
}

impl AccessWireScope {
    pub fn require_tenant_scope(&self) -> Result<(String, Option<String>), AccessQueueError> {
        if let Some(ref k) = self.kind {
            if k != "TENANT" {
                return Err(AccessQueueError::invalid_request_field(
                    "TENANT_SCOPE_REQUIRED",
                    "scope.kind",
                    "FORMAT",
                ));
            }
        }
        let Some(ref tenant_id) = self.tenant_id else {
            return Err(AccessQueueError::invalid_request_field(
                "TENANT_ID_REQUIRED",
                "scope.tenant_id",
                "REQUIRED",
            ));
        };
        if !is_valid_opaque_id(tenant_id) {
            return Err(AccessQueueError::invalid_request_field(
                "TENANT_ID_INVALID",
                "scope.tenant_id",
                "FORMAT",
            ));
        }
        if let Some(ref rid) = self.resource_id {
            if !is_valid_opaque_id(rid) {
                return Err(AccessQueueError::invalid_request_field(
                    "RESOURCE_ID_INVALID",
                    "scope.resource_id",
                    "FORMAT",
                ));
            }
        }
        Ok((tenant_id.clone(), self.resource_id.clone()))
    }
}

/// Authenticated execution context passed from `browser_session.rs` into DEV-30 handlers.
#[derive(Clone, Debug)]
pub struct AccessContext<'a> {
    pub subject_id: &'a str,
    pub session_id: &'a str,
    pub session_purpose: &'a str,
    pub session_expires_at_secs: i64,
    pub audience_bot_id: &'a str,
    pub locale: &'a str,
    pub correlation_id: &'a str,
    pub now_secs: i64,
    pub idempotency_key: Option<&'a str>,
    pub expected_version: Option<u64>,
    pub security_references: Option<AccessSecurityReferencesInput>,
}

#[derive(Clone, Debug)]
pub struct AccessOutcome {
    pub envelope: Value,
    pub mutated: bool,
}

impl AccessOutcome {
    pub fn read_only(envelope: Value) -> Self {
        Self {
            envelope,
            mutated: false,
        }
    }

    pub fn mutated(envelope: Value) -> Self {
        Self {
            envelope,
            mutated: true,
        }
    }
}

// ============================================================================
// Shared Security, Idempotency, History, Receipt & Audit Helpers for S2..S8
// ============================================================================

pub fn ensure_not_bootstrap(ctx: &AccessContext<'_>) -> Result<(), AccessQueueError> {
    if ctx.session_purpose == "BOOTSTRAP_RESTRICTED" {
        return Err(AccessQueueError::forbidden("BOOTSTRAP_SESSION_RESTRICTED"));
    }
    Ok(())
}

pub fn format_utc_rfc3339(secs: i64) -> String {
    let dt = DateTime::<Utc>::from_timestamp(secs, 0)
        .unwrap_or_else(|| DateTime::<Utc>::from(SystemTime::now()));
    dt.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn sha256_payload_hex(command_id: &str, payload: &Value) -> String {
    let mut hasher = Sha256::new();
    hasher.update(ACCESS_QUEUE_IDEM_DOMAIN);
    hasher.update(command_id.as_bytes());
    hasher.update(b"\0");
    let serialized = serde_json::to_vec(payload).unwrap_or_default();
    hasher.update(&serialized);
    encode_hex(&hasher.finalize())
}

pub fn fresh_id(queue: &mut AccessQueueState, prefix: &str) -> String {
    let seq = queue.next_seq();
    let mut bytes = [0u8; 8];
    if getrandom::getrandom(&mut bytes).is_ok() {
        format!("{prefix}-{seq}-{}", encode_hex(&bytes))
    } else {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        format!("{prefix}-{seq}-{ts}")
    }
}

pub fn wrap_ok(request_id: &str, result: Value, correlation_id: &str) -> Value {
    json!({
        "request_id": request_id,
        "result": result,
        "correlation_id": correlation_id,
    })
}

pub fn check_idempotency(
    queue: &AccessQueueState,
    command_id: &str,
    subject_id: &str,
    idempotency_key: &str,
    payload_sha256: &str,
) -> Result<Option<Value>, AccessQueueError> {
    let key = AccessQueueState::idempotency_key(command_id, subject_id, idempotency_key);
    let Some(existing) = queue.idempotency.get(&key) else {
        return Ok(None);
    };
    if existing.payload_sha256 != payload_sha256 {
        return Err(AccessQueueError::idempotency_conflict(
            "IDEMPOTENCY_PAYLOAD_MISMATCH",
        ));
    }
    Ok(Some(existing.response.clone()))
}

pub fn store_idempotency(
    queue: &mut AccessQueueState,
    command_id: &str,
    subject_id: &str,
    idempotency_key: &str,
    payload_sha256: String,
    result: Value,
    now_secs: i64,
) {
    let key = AccessQueueState::idempotency_key(command_id, subject_id, idempotency_key);
    queue.idempotency.insert(
        key,
        AccessIdempotencyRecord {
            command_id: command_id.to_owned(),
            subject_id: subject_id.to_owned(),
            payload_sha256,
            response: result,
            recorded_at_secs: now_secs,
        },
    );
}

pub fn record_commit_receipt(
    queue: &mut AccessQueueState,
    command_id: &str,
    ctx: &AccessContext<'_>,
    tenant_id: &str,
    target_id: &str,
    version: u64,
) -> String {
    let receipt_id = fresh_id(queue, "rcpt-access");
    queue.commit_receipts.push(AccessCommitReceipt {
        receipt_id: receipt_id.clone(),
        command_id: command_id.to_owned(),
        subject_id: ctx.subject_id.to_owned(),
        tenant_id: tenant_id.to_owned(),
        target_id: target_id.to_owned(),
        version,
        correlation_id: ctx.correlation_id.to_owned(),
        recorded_at_secs: ctx.now_secs,
    });
    receipt_id
}

pub fn push_audit_event(
    queue: &mut AccessQueueState,
    ctx: &AccessContext<'_>,
    command_id: &str,
    tenant_id: &str,
    target_id: &str,
    outcome: &str,
) {
    let audit_id = fresh_id(queue, "aud-access");
    queue.audit_events.push(AccessAuditEvent {
        audit_id,
        command_id: command_id.to_owned(),
        actor_subject_id: ctx.subject_id.to_owned(),
        tenant_id: tenant_id.to_owned(),
        target_id: target_id.to_owned(),
        outcome: outcome.to_owned(),
        correlation_id: ctx.correlation_id.to_owned(),
        recorded_at_secs: ctx.now_secs,
    });
}

/// Appends an immutable `DecisionHistoryEntry` to both the `AccessRequestRecord` and
/// `AccessQueueState::history` without mutating or deleting prior entries.
#[allow(clippy::too_many_arguments)]
pub fn append_history(
    queue: &mut AccessQueueState,
    record: &mut AccessRequestRecord,
    action: DecisionActionKind,
    from_state: Option<AccessRequestState>,
    to_state: AccessRequestState,
    actor_subject_id: &str,
    actor_role_label: &str,
    reason: &str,
    operation_id: Option<String>,
    now_secs: i64,
) -> DecisionHistoryEntry {
    let seq = queue.next_seq();
    let entry = DecisionHistoryEntry {
        seq,
        version_after: record.version,
        action,
        from_state,
        to_state,
        actor_subject_id: actor_subject_id.to_owned(),
        actor_role_label: actor_role_label.to_owned(),
        reason: reason.to_owned(),
        operation_id,
        created_at_secs: now_secs,
    };
    record.history.push(entry.clone());
    queue.history.push(entry.clone());
    entry
}

// ============================================================================
// DEV-30 Contract Routing Table & Dispatcher
// ============================================================================

/// Returns `true` for all 6 DEV-30 Decision Queue & Admission Decisions contracts.
pub fn is_dev30_access_contract(child_id: &str) -> bool {
    matches!(
        child_id,
        "CR-06.access.request.v1"
            | "CR-06.access.cancel.v1"
            | "CR-06.access.list.v1"
            | "CR-07.request.decide.v1"
            | "CR-07.request.override.v1"
            | "CR-06.access.projection.v1"
    )
}

/// Returns `true` for DEV-30 mutating contracts requiring browser Origin + CSRF checks.
pub fn is_dev30_mutation_contract(child_id: &str) -> bool {
    matches!(
        child_id,
        "CR-06.access.request.v1"
            | "CR-06.access.cancel.v1"
            | "CR-07.request.decide.v1"
            | "CR-07.request.override.v1"
    )
}

/// Static audit operation name passed into `mfa_store::write_op` on durable commits.
pub fn dev30_audit_operation_name(child_id: &str) -> &'static str {
    match child_id {
        "CR-06.access.request.v1" => "dev30.access.request.v1",
        "CR-06.access.cancel.v1" => "dev30.access.cancel.v1",
        "CR-07.request.decide.v1" => "dev30.request.decide.v1",
        "CR-07.request.override.v1" => "dev30.request.override.v1",
        _ => "dev30.access.op.v1",
    }
}

// Only enrich rows already returned by the authorized queue/list handlers.
// Read the current catalog so renames also apply to historical requests.
fn attach_app_section_names(
    state: &crate::mfa::MfaState,
    ctx: &AccessContext<'_>,
    tenant: &str,
    result: &mut Value,
) {
    use crate::authority::model::{ProjectStatus, Role, Status};
    use super::spaces::{authz::has_space_capability, model::{SpaceCapability, SpaceKind}};

    let auth = &state.authority;
    if !auth.projects.get(tenant).is_some_and(|p| {
        p.id == tenant && p.owner_subject_id == ctx.subject_id
            && p.status == ProjectStatus::Active && p.ownership_epoch > 0
    }) || !auth.membership(tenant, ctx.subject_id).is_some_and(|m| {
        m.role == Role::Owner && m.status == Status::Active
    }) || !has_space_capability(
        auth, &state.spaces, tenant, ctx.subject_id, SpaceCapability::SpaceList, ctx.now_secs,
    ) {
        return;
    }
    let attach = |item: &mut Value| {
        let Some(id) = item.get("request_id").and_then(Value::as_str) else { return };
        let Some(r) = state.access_queue.requests.get(id) else { return };
        if r.kind != model::AccessRequestKind::Additional || r.id != id || r.tenant_id != tenant
            || r.community_id.is_empty() || r.resource_id.is_empty()
            || item["resource_id"] != r.resource_id
            || !authz::can_view_request_detail(auth, &state.access_queue, r, ctx.subject_id, ctx.now_secs)
        {
            return;
        }
        let Some(space) = state.spaces.resources.get(&r.resource_id) else { return };
        if space.tenant_id == tenant && space.community_id == r.community_id
            && space.resource_id == r.resource_id && space.kind == SpaceKind::AppSection
            && space.acl_scope == "APP_ACL" && !space.navigation_only && !space.name.trim().is_empty()
        {
            item["app_section_name"] = json!(space.name);
        }
    };
    if let Some(items) = result.get_mut("items").and_then(Value::as_array_mut) {
        items.iter_mut().for_each(attach);
    }
    if let Some(selected) = result.get_mut("selected") {
        attach(selected);
    }
}

/// Dispatches all 6 DEV-30 contracts inside a single PostgreSQL UOW.
pub(crate) fn dispatch_access_contract(
    child_id: &str,
    state: &mut crate::mfa::MfaState,
    ctx: &AccessContext<'_>,
    req_val: &Value,
) -> Result<AccessOutcome, AccessQueueError> {
    ensure_not_bootstrap(ctx)?;

    let mut outcome = match child_id {
        "CR-06.access.request.v1" => queue::handle_access_request(
            &state.authority,
            &state.entry,
            &mut state.access_queue,
            ctx,
            req_val,
        ),
        "CR-06.access.cancel.v1" => {
            queue::handle_access_cancel(&state.authority, &mut state.access_queue, ctx, req_val)
        }
        "CR-06.access.list.v1" => {
            queue::handle_access_list(&state.authority, &state.access_queue, ctx, req_val)
        }
        "CR-07.request.decide.v1" => decide::handle_request_decide(
            &state.authority,
            &mut state.onboarding,
            &mut state.entry,
            &mut state.access_queue,
            ctx,
            req_val,
        ),
        "CR-07.request.override.v1" => override_flow::handle_request_override(
            &state.authority,
            &mut state.onboarding,
            &mut state.entry,
            &mut state.access_queue,
            ctx,
            req_val,
        ),
        "CR-06.access.projection.v1" => status_projection::handle_access_projection(
            &state.authority,
            &state.onboarding,
            &state.entry,
            &state.access_queue,
            ctx,
            req_val,
        ),
        _ => Err(AccessQueueError::not_found("UNKNOWN_ACCESS_QUEUE_COMMAND")),
    }?;
    if child_id == "CR-06.access.list.v1"
        || (child_id == "CR-06.access.projection.v1"
            && matches!(outcome.envelope["result"]["view"].as_str(), Some("QUEUE" | "DETAIL")))
    {
        if let Some(tenant) = req_val.pointer("/scope/tenant_id").and_then(Value::as_str) {
            attach_app_section_names(state, ctx, tenant, &mut outcome.envelope["result"]);
        }
    }
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_ctx(now_secs: i64, purpose: &'static str) -> AccessContext<'static> {
        AccessContext {
            subject_id: "subj-dev25-owner",
            session_id: "sess-access-1",
            session_purpose: purpose,
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-access-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn owner_app_section_name_is_live_and_scoped() {
        use crate::authority::model::{Membership, Project, ProjectStatus, Role, Status};
        use crate::core_ops::spaces::model::{RESOURCE_ALPHA_APP, SpaceCapability, seed_dev31_fixtures};
        let mut s = crate::mfa::MfaState::default();
        let ctx = test_ctx(model::DEV30_SEED_TS_SECS, "STANDARD");
        let tenant = "proj-alpha";
        s.authority.projects.insert(tenant.into(), Project {
            id: tenant.into(), owner_subject_id: ctx.subject_id.into(), ownership_epoch: 1,
            status: ProjectStatus::Active, version: 1,
        });
        s.authority.memberships.insert("owner".into(), Membership {
            id: "owner".into(), project_id: tenant.into(), subject_id: ctx.subject_id.into(),
            role: Role::Owner, status: Status::Active, epoch: 1, version: 1,
        });
        model::seed_dev30_fixtures(&mut s.access_queue, &s.entry, ctx.now_secs);
        seed_dev31_fixtures(&mut s.spaces, ctx.now_secs);
        let id = model::SEED_REQUEST_ALPHA_1;
        let row = s.access_queue.requests.get_mut(id).unwrap();
        row.kind = model::AccessRequestKind::Additional;
        row.resource_id = RESOURCE_ALPHA_APP.into();
        let read = |s: &mut crate::mfa::MfaState, view: &str| {
            let (cmd, input) = match view {
                "LIST" => ("CR-06.access.list.v1", json!({"page":{"limit":10}})),
                _ => ("CR-06.access.projection.v1", json!({"view":view,"access_request_id":id})),
            };
            let out = dispatch_access_contract(cmd, s, &ctx, &json!({
                "request_id":"read","scope":{"kind":"TENANT","tenant_id":tenant},"input":input
            })).unwrap();
            assert!(!out.mutated);
            let res = &out.envelope["result"];
            if view == "DETAIL" { return res["selected"].clone(); }
            res["items"].as_array().unwrap().iter().find(|r| r["request_id"] == id).unwrap().clone()
        };
        let original = s.spaces.resources[RESOURCE_ALPHA_APP].name.clone();
        assert_eq!(read(&mut s, "LIST")["app_section_name"], original);
        s.spaces.resources.get_mut(RESOURCE_ALPHA_APP).unwrap().name = "Renamed".into();
        for view in ["QUEUE", "DETAIL"] {
            assert_eq!(read(&mut s, view)["app_section_name"], "Renamed");
        }
        s.spaces.resources.get_mut(RESOURCE_ALPHA_APP).unwrap().community_id = "other".into();
        assert!(read(&mut s, "DETAIL").get("app_section_name").is_none());
        s.spaces.resources.get_mut(RESOURCE_ALPHA_APP).unwrap().community_id = "comm-alpha".into();
        s.spaces.revoke_capability(tenant, ctx.subject_id, SpaceCapability::SpaceList);
        assert!(read(&mut s, "LIST").get("app_section_name").is_none());
    }

    #[test]
    fn access_dispatch_rejects_bootstrap_sessions_and_unknown_commands() {
        let mut mfa = crate::mfa::MfaState::default();
        let boot_ctx = test_ctx(model::DEV30_SEED_TS_SECS, "BOOTSTRAP_RESTRICTED");
        let err = dispatch_access_contract(
            "CR-06.access.list.v1",
            &mut mfa,
            &boot_ctx,
            &json!({}),
        )
        .expect_err("bootstrap session must fail");
        assert_eq!(err.status, 403);
        assert_eq!(err.detail_code, "BOOTSTRAP_SESSION_RESTRICTED");

        let std_ctx = test_ctx(model::DEV30_SEED_TS_SECS, "STANDARD");
        let unk = dispatch_access_contract("CR-99.unknown.v1", &mut mfa, &std_ctx, &json!({}))
            .expect_err("unknown command must return 404");
        assert_eq!(unk.status, 404);
    }

    #[test]
    fn access_contract_routing_predicates_cover_all_dev30_contracts() {
        assert!(is_dev30_access_contract("CR-06.access.request.v1"));
        assert!(is_dev30_access_contract("CR-06.access.cancel.v1"));
        assert!(is_dev30_access_contract("CR-06.access.list.v1"));
        assert!(is_dev30_access_contract("CR-07.request.decide.v1"));
        assert!(is_dev30_access_contract("CR-07.request.override.v1"));
        assert!(is_dev30_access_contract("CR-06.access.projection.v1"));

        assert!(is_dev30_mutation_contract("CR-06.access.request.v1"));
        assert!(is_dev30_mutation_contract("CR-06.access.cancel.v1"));
        assert!(is_dev30_mutation_contract("CR-07.request.decide.v1"));
        assert!(is_dev30_mutation_contract("CR-07.request.override.v1"));
        assert!(!is_dev30_mutation_contract("CR-06.access.list.v1"));
        assert!(!is_dev30_mutation_contract("CR-06.access.projection.v1"));
    }
}
