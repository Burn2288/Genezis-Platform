//! The browser dispatcher owns the locked transaction. Any error must roll it back.
use super::*;
use crate::{
    byob::{custody::PrivateCustody, disconnect, rotation},
    identity::store::{DbUtc, IdentityUnitOfWork},
    mfa::{MfaState, shared::VerifiedActor},
};

pub(crate) const ROTATE: &str = "CR-01.binding.rotate.v1";
pub(crate) const DISCONNECT: &str = "CR-01.binding.disconnect.v1";
fn denied() -> ManagementError {
    ManagementError::forbidden("BYOB_LIFECYCLE_DENIED")
}

pub(super) fn current<'a>(
    s: &'a MfaState,
    tenant: &str,
    id: &str,
) -> Result<&'a BotBindingRecord, ManagementError> {
    let m = &s.management_ops;
    let b = m.bindings.get(id).ok_or_else(denied)?;
    let native = s.byob.bindings.get(id).ok_or_else(denied)?;
    let group = m.resources.get(&b.primary_resource_id).ok_or_else(denied)?;
    if !tenant.starts_with("ft-project-")
        || b.project_id != tenant
        || b.binding_id != id
        || b.binding_state != "ACTIVE"
        || native.status != ByobBindingStatus::Active
        || native.project_id != tenant
        || native.id != id
        || native.bot_id != b.bot_id
        || native.primary_resource_id != b.primary_resource_id
        || native.version != b.version
        || native.epoch != b.binding_epoch
        || native.credential_epoch != b.credential_epoch
        || native.custody_receipt_id != b.custody_receipt_id
        || group.tenant_id != tenant
        || group.resource_id != b.primary_resource_id
        || group.resource_type != "GROUP"
        || group.role != "PRIMARY"
    {
        return Err(denied());
    }
    Ok(b)
}

pub(super) fn staged<'a>(
    s: &'a MfaState, tenant: &str, id: &str, resource: &str,
) -> Result<&'a BotBindingRecord, ManagementError> {
    let b = s.management_ops.bindings.get(id).ok_or_else(denied)?;
    let n = s.byob.bindings.get(id).ok_or_else(denied)?;
    let r = s.management_ops.resources.get(resource).ok_or_else(denied)?;
    let old = s.byob.custody_receipts.get(&n.custody_receipt_id).ok_or_else(denied)?;
    let projection = s.management_ops.custody_receipts.get(&n.custody_receipt_id).ok_or_else(denied)?;
    if !tenant.starts_with("ft-project-") || b.project_id != tenant || n.project_id != tenant
        || b.binding_id != id || n.id != id || n.bot_id != b.bot_id
        || b.binding_state != "STAGED" || n.status != ByobBindingStatus::Staged
        || n.primary_resource_id != resource || b.primary_resource_id != resource
        || n.version != b.version || n.epoch != b.binding_epoch || n.credential_epoch != b.credential_epoch
        || n.custody_receipt_id != b.custody_receipt_id || old.binding_id.as_deref() != Some(id)
        || projection.binding_id != id || projection.resource_id != resource || projection.tenant_id != tenant
        || old.view.bot_id != n.bot_id || old.version != projection.receipt_version
        || r.tenant_id != tenant || r.role != "PRIMARY" || r.resource_type != "GROUP"
        || s.byob.bindings.values().any(|x| x.id != id && x.project_id == tenant && x.primary_resource_id == resource
            && matches!(x.status, ByobBindingStatus::Active | ByobBindingStatus::Staged)) {
        return Err(denied());
    }
    Ok(b)
}

// The original receipt stays consumed. Only the newly observed receipt may be used to activate.
pub(super) fn replace_staged_receipt(
    s: &mut MfaState, b: &BotBindingRecord, id: &str, now: i64,
) -> Result<(), ManagementError> {
    let version = b.version.checked_add(1).ok_or_else(denied)?;
    let old = s.management_ops.custody_receipts.get_mut(&b.custody_receipt_id).ok_or_else(denied)?;
    if old.expires_at_secs > now || id == b.custody_receipt_id { return Err(denied()); }
    old.receipt_usable = false;
    let new = s.byob.custody_receipts.get_mut(id).ok_or_else(denied)?;
    new.version = 2;
    new.binding_id = Some(b.binding_id.clone());
    let row = s.management_ops.custody_receipts.get_mut(id).ok_or_else(denied)?;
    row.receipt_version = new.version;
    row.binding_id = b.binding_id.clone();
    let native = s.byob.bindings.get_mut(&b.binding_id).ok_or_else(denied)?;
    native.custody_receipt_id = id.into();
    native.version = version;
    let projected = s.management_ops.bindings.get_mut(&b.binding_id).ok_or_else(denied)?;
    projected.custody_receipt_id = id.into();
    projected.version = version;
    projected.updated_at_secs = now;
    s.byob.validate_bindings().map_err(|_| denied())
}

// ROTATE uses the full D2 input. Keep the closed initial intake DTO unchanged.
pub(super) fn intake(
    s: &MfaState,
    raw: &Value,
) -> Result<LiveStageCustodyRequest, ManagementError> {
    let invalid = || ManagementError::invalid_request("INVALID_CUSTODY_INTAKE_REQUEST");
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if let Some(id) = raw["input"].get("recheck_binding_id") {
        if std::env::var("GENEZIS_FT_PROFILE").as_deref() != Ok("operator-v1")
            || raw["input"]["purpose"] != "STAGE" || raw["input"].get("token").is_some() {
            return Err(invalid());
        }
        let mut normalized = raw.clone();
        let input = normalized["input"].as_object_mut().ok_or_else(invalid)?;
        input.remove("recheck_binding_id");
        input.insert("token".into(), json!(""));
        let r: LiveStageCustodyRequest = serde_json::from_value(normalized).map_err(|_| invalid())?;
        let (tenant, _, _) = r.scope.require_tenant_scope()?;
        staged(s, &tenant, id.as_str().ok_or_else(invalid)?, &r.input.resource_id)?;
        return Ok(r);
    }
    if raw["input"]["purpose"] != "ROTATE" {
        let r: LiveStageCustodyRequest =
            serde_json::from_value(raw.clone()).map_err(|_| invalid())?;
        if r.input.purpose != "STAGE" {
            return Err(invalid());
        }
        return Ok(r);
    }
    let r: CustodyIntakeRequest = serde_json::from_value(raw.clone()).map_err(|_| invalid())?;
    let (tenant, res, _) = r.scope.require_tenant_scope()?;
    let i = r.input;
    let b = current(s, &tenant, &i.binding_id)?;
    let g = &s.management_ops.resources[&b.primary_resource_id];
    if res.is_some()
        || i.resource_id != b.primary_resource_id
        || i.expected_binding_version != b.version
        || i.expected_credential_epoch != b.credential_epoch
        || !is_valid_opaque_id(&i.intent_id)
        || g.evidence_id.as_ref() != Some(&i.control_evidence_id)
        || g.version != r.expected_version
    {
        return Err(denied());
    }
    Ok(LiveStageCustodyRequest {
        request_id: r.request_id,
        idempotency_key: r.idempotency_key,
        scope: r.scope,
        expected_version: r.expected_version,
        security_references: r.security_references,
        input: LiveStageCustodyInput {
            resource_id: i.resource_id,
            purpose: i.purpose,
            token: i.token,
        },
    })
}

pub(super) fn target(
    s: &MfaState,
    cmd: &str,
    raw: &Value,
    now: i64,
) -> Result<(String, String, u64), ManagementError> {
    let (scope, id, version, receipt) = match cmd {
        ROTATE => {
            let r: BindingRotateRequest =
                serde_json::from_value(raw.clone()).map_err(|_| denied())?;
            (
                r.scope,
                r.input.binding_id,
                r.expected_version,
                Some(r.input.custody_receipt_id),
            )
        }
        DISCONNECT => {
            let r: BindingDisconnectRequest =
                serde_json::from_value(raw.clone()).map_err(|_| denied())?;
            (r.scope, r.input.binding_id, r.expected_version, None)
        }
        _ => return Err(denied()),
    };
    let (tenant, res, _) = scope.require_tenant_scope()?;
    let b = current(s, &tenant, &id)?;
    if res.is_some()
        || version != b.version
        || version == 0
        || !["request_id", "idempotency_key"]
            .iter()
            .all(|k| raw[*k].as_str().is_some_and(is_valid_opaque_id))
    {
        return Err(denied());
    }
    if let Some(rid) = receipt {
        let r = s
            .management_ops
            .custody_receipts
            .get(&rid)
            .ok_or_else(denied)?;
        let saved = s.byob.custody_receipts.get(&rid).ok_or_else(denied)?;
        if r.purpose != "ROTATE"
            || r.tenant_id != tenant
            || r.resource_id != b.primary_resource_id
            || r.bot_id != b.bot_id
            || r.binding_id != id
            || r.credential_version != b.credential_epoch
            || r.custody_receipt_id != rid
            || !r.receipt_usable
            || r.receipt_state != "STORED"
            || saved.binding_id.is_some()
            || saved.version != r.receipt_version
            || now < r.created_at_secs
            || now >= r.expires_at_secs
        {
            return Err(denied());
        }
    }
    Ok((tenant, id, version))
}

pub(crate) fn handle(
    state: &mut MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    custody: &PrivateCustody,
    cmd: &str,
    raw: &Value,
    mutation_receipt: &str,
) -> Result<ManagementOutcome, ManagementError> {
    let now = clock.value().timestamp();
    let (tenant, id, version) = target(state, cmd, raw, now)?;
    let b = current(state, &tenant, &id)?.clone();
    let key = raw["idempotency_key"].as_str().ok_or_else(denied)?;
    let digest = sha256_domain_hex(IDEM_PAYLOAD_DOMAIN, raw.to_string().as_bytes());
    if check_idempotency(&state.management_ops, cmd, actor.subject_id(), key, &digest)?.is_some() {
        return Err(ManagementError::idempotency_conflict(
            "LIVE_REQUEST_ALREADY_COMPLETED",
        ));
    }
    let (status, reason) = if cmd == ROTATE {
        let rid = raw["input"]["custody_receipt_id"]
            .as_str()
            .ok_or_else(denied)?;
        let receipt = live_error(custody.resolve(rid, actor, uow, &tenant, clock))?;
        let plan = live_error(rotation::plan_rotation(
            &state.byob,
            &state.authority,
            actor,
            uow,
            rotation::RotationRequest {
                binding_id: id.clone(),
                expected_version: version,
                expected_binding_epoch: b.binding_epoch,
                expected_credential_epoch: b.credential_epoch,
                new_custody_receipt_id: rid.into(),
            },
            &receipt,
            clock,
        ))?;
        consume_native_management_assurance(state, actor, uow, clock, cmd, raw, mutation_receipt)?;
        live_error(rotation::apply_rotation(
            &mut state.byob,
            &state.authority,
            actor,
            uow,
            plan,
            &receipt,
            clock,
        ))?;
        let row = state
            .management_ops
            .custody_receipts
            .get_mut(rid)
            .ok_or_else(denied)?;
        row.receipt_usable = false;
        row.receipt_version = state.byob.custody_receipts[rid].version;
        ("ACTIVE", "BINDING_CREDENTIAL_ROTATED")
    } else {
        let plan = live_error(disconnect::plan_disable(
            &state.byob,
            &state.authority,
            actor,
            uow,
            disconnect::DisableRequest {
                binding_id: id.clone(),
                expected_version: version,
                expected_binding_epoch: b.binding_epoch,
                expected_credential_epoch: b.credential_epoch,
            },
            clock.value(),
        ))?;
        consume_native_management_assurance(state, actor, uow, clock, cmd, raw, mutation_receipt)?;
        live_error(disconnect::apply_disable(
            &mut state.byob,
            &state.authority,
            actor,
            uow,
            plan,
            clock.value(),
        ))?;
        ("DISABLED", "BINDING_DISCONNECTED")
    };
    let native = &state.byob.bindings[&id];
    let m = &mut state.management_ops;
    let row = m.bindings.get_mut(&id).ok_or_else(denied)?;
    row.custody_receipt_id = native.custody_receipt_id.clone();
    row.binding_epoch = native.epoch;
    row.credential_epoch = native.credential_epoch;
    row.version = native.version;
    row.binding_state = status.into();
    row.external_state = "UNKNOWN".into();
    row.updated_at_secs = now;
    if cmd == DISCONNECT {
        row.guard_assigned = false;
    }
    let context = ActorContext {
        subject_id: actor.subject_id(),
        session_id: actor.session_id(),
        purpose: "STANDARD",
        now_secs: now,
        session_expires_at_secs: actor.not_after().timestamp(),
        correlation_id: mutation_receipt,
    };
    let op = record_operation(
        m,
        &tenant,
        Some(&b.primary_resource_id),
        cmd,
        &context,
        "SUCCEEDED",
        status,
        "UNKNOWN",
        None,
        "Local binding updated. External state unconfirmed.",
        reason,
    );
    let mut result =
        json!({"binding_id":id,"version":native.version,"state":status,"operation_id":op});
    if cmd == ROTATE {
        result["credential_epoch"] = json!(native.credential_epoch);
    } else {
        result["external_state"] = json!("UNKNOWN");
    }
    store_idempotency(m, cmd, actor.subject_id(), key, digest, result.clone());
    Ok(ManagementOutcome {
        envelope: wrap_ok(
            raw["request_id"].as_str().ok_or_else(denied)?,
            result,
            mutation_receipt,
        ),
        mutated: true,
        upgrade_bootstrap_session: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn byob_lifecycle_checks_pins_without_external_effects() {
        let mut state = crate::mfa::MfaState::default();
        let tenant = "ft-project-test";
        state.authority.projects.insert(
            tenant.into(),
            Project {
                id: tenant.into(),
                owner_subject_id: "owner".into(),
                ownership_epoch: 1,
                version: 2,
                status: ProjectStatus::Active,
            },
        );
        state.management_ops.resources.insert(
            "r".into(),
            ManagedResourceRecord {
                resource_id: "r".into(),
                tenant_id: tenant.into(),
                community_id: "c".into(),
                name: "primary".into(),
                resource_type: "GROUP".into(),
                kind: "TELEGRAM_GROUP".into(),
                role: "PRIMARY".into(),
                state: "ACTIVE".into(),
                provider_chat_id: Some("-10".into()),
                can_invite_users: Some(true),
                is_administrator: Some(true),
                evidence_id: Some("e".into()),
                reason_code: Some("LIVE_TELEGRAM_ADMIN_OBSERVED".into()),
                observed_at: Some("2025-01-01T00:00:00Z".into()),
                guard_capability: "CAPABLE".into(),
                guard_assignment: "UNASSIGNED".into(),
                version: 2,
                created_at_secs: 1,
                updated_at_secs: 2,
            },
        );
        state.byob.bindings.insert(
            "b".into(),
            ByobBotBinding {
                id: "b".into(),
                project_id: tenant.into(),
                bot_id: "bot".into(),
                primary_resource_id: "r".into(),
                version: 2,
                epoch: 1,
                credential_epoch: 1,
                status: ByobBindingStatus::Active,
                custody_receipt_id: "receipt".into(),
                staged_by: "owner".into(),
                audience: "a".into(),
                ownership_epoch: 1,
                created_at: 1,
                activated_at: Some(2),
                control_evidence_id: Some("e".into()),
            },
        );
        state.management_ops.bindings.insert(
            "b".into(),
            BotBindingRecord {
                binding_id: "b".into(),
                project_id: tenant.into(),
                bot_id: "bot".into(),
                primary_resource_id: "r".into(),
                custody_receipt_id: "receipt".into(),
                binding_state: "ACTIVE".into(),
                binding_epoch: 1,
                credential_epoch: 1,
                version: 2,
                rights: vec![],
                guard_capable: true,
                guard_assigned: false,
                checked_at: None,
                external_state: "OBSERVED_ONLY".into(),
                created_at_secs: 1,
                updated_at_secs: 2,
            },
        );

        let mut q = json!({"scope":{"kind":"TENANT","tenant_id":tenant},"request_id":"req","idempotency_key":"key",
            "expected_version":2,"input":{"binding_id":"b"}});
        assert!(target(&state, DISCONNECT, &q, 10).is_ok());
        q["expected_version"] = json!(1);
        assert!(target(&state, DISCONNECT, &q, 10).is_err());
        q["expected_version"] = json!(2);
        q["input"]["custody_receipt_id"] = json!("missing");
        assert!(target(&state, ROTATE, &q, 10).is_err());
        q["input"] = json!({"resource_id":"r","purpose":"ROTATE","binding_id":"b","expected_binding_version":2,
            "expected_credential_epoch":1,"control_evidence_id":"e","intent_id":"req","token":"synthetic-only"});
        assert!(intake(&state, &q).is_ok());
        q["input"]["expected_credential_epoch"] = json!(2);
        assert!(intake(&state, &q).is_err());
        assert_eq!(state.byob.bindings["b"].status, ByobBindingStatus::Active);
        assert_eq!(state.management_ops.operations.len(), 0);
    }
}
