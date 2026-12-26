//! Locked live BYOB transitions. The dispatcher commits proof, audit and binding together.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) mod reviews;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) mod details;
use super::*;
use crate::{
    byob::{
        custody::PrivateCustody,
        resources::LiveResourceProvider,
        transfer::{self, TransferMutation, TransferStatus},
    },
    identity::store::{DbUtc, IdentityUnitOfWork},
    mfa::{MfaState, shared::VerifiedActor},
};
pub(crate) const COMMAND: &str = "CR-01.binding.transfer.v1";
const ACTIVATE: &str = "CR-01.binding.activate.v1";
fn denied() -> ManagementError {
    ManagementError::forbidden("BINDING_TRANSFER_UNAVAILABLE")
}

pub(super) fn release_target(
    s: &MfaState,
    raw: &Value,
) -> Result<(String, String, u64, String), ManagementError> {
    let r: BindingTransferRequest = serde_json::from_value(raw.clone()).map_err(|_| denied())?;
    let (tenant, resource, _) = r.scope.require_tenant_scope()?;
    let src = byob_lifecycle::current(s, &tenant, &r.input.binding_id)?;
    let target = &r.input.target_tenant_id;
    if !is_valid_opaque_id(&r.request_id)
        || !is_valid_opaque_id(&r.idempotency_key)
        || resource.is_some()
        || src.version != r.expected_version
        || target == &tenant
        || !target.starts_with("ft-project-")
        || s.authority
            .projects
            .get(target)
            .is_none_or(|p| p.status != ProjectStatus::Active)
    {
        return Err(denied());
    }
    let target_id = staged_target(s, &src.bot_id, target)?;
    Ok((tenant, src.binding_id.clone(), src.version, target_id.to_owned()))
}

fn staged_target<'a>(s: &'a MfaState, bot: &str, target: &str) -> Result<&'a str, ManagementError> {
    // D2 supplies a tenant, not a target binding. Never guess between candidates.
    let mut choices = s.byob.bindings.values().filter(|b| {
        b.project_id == target && b.bot_id == bot && b.status == ByobBindingStatus::Staged
    });
    let b = choices.next().ok_or_else(denied)?;
    let row = s.management_ops.bindings.get(&b.id).ok_or_else(denied)?;
    if choices.next().is_some()
        || b.version != 1
        || row.version != 1
        || row.binding_state != "STAGED"
        || row.project_id != target
        || row.bot_id != b.bot_id
        || row.primary_resource_id != b.primary_resource_id
        || row.binding_id != b.id
        || row.custody_receipt_id != b.custody_receipt_id
    {
        return Err(denied());
    }
    Ok(&b.id)
}

pub(crate) fn pending<'a>(state: &'a MfaState, id: &str) -> Option<&'a transfer::TransferRecord> {
    state
        .byob
        .transfers
        .records
        .values()
        .find(|r| r.target_binding_id == id && r.status == TransferStatus::Released)
}

fn require_review(raw: &Value) -> Result<(), ManagementError> {
    let refs = &raw["security_references"];
    if !refs["proof_id"]
        .as_str()
        .is_some_and(|p| is_valid_opaque_id(p) && !p.starts_with("ftc-"))
        || !refs["approval_ids"]
            .as_array()
            .is_some_and(|a| a.len() == 1 && a[0].as_str().is_some_and(is_valid_opaque_id))
    {
        return Err(ManagementError::forbidden("INDEPENDENT_APPROVAL_REQUIRED"));
    }
    Ok(())
}

// Called in place of the legacy transfer for FT and before regular activation
// for an addressed transfer. No device-only substitute for independent review.
pub(crate) fn handle(
    s: &mut MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    custody: &PrivateCustody,
    provider: &LiveResourceProvider,
    cmd: &str,
    raw: &Value,
    mutation_receipt: &str,
) -> Result<ManagementOutcome, ManagementError> {
    require_review(raw)?;
    let now = clock.value().timestamp();
    let tenant = actor.tenant_id().ok_or_else(denied)?;
    if !matches!(cmd, COMMAND | ACTIVATE)
        || !tenant.starts_with("ft-project-")
        || raw["scope"] != json!({"kind":"TENANT","tenant_id":tenant})
        || !uow.matches_binding(clock.binding())
    {
        return Err(denied());
    }
    live_error(crate::byob::binding::authorize_owner(
        &s.authority,
        actor,
        uow,
        tenant,
        clock.value(),
    ))?;
    let id = raw["input"]["binding_id"].as_str().ok_or_else(denied)?;
    let request_id = raw["request_id"]
        .as_str()
        .filter(|v| is_valid_opaque_id(v))
        .ok_or_else(denied)?;
    let key = raw["idempotency_key"]
        .as_str()
        .filter(|v| is_valid_opaque_id(v))
        .ok_or_else(denied)?;
    let digest = sha256_domain_hex(IDEM_PAYLOAD_DOMAIN, raw.to_string().as_bytes());
    if let Some(result) =
        check_idempotency(&s.management_ops, cmd, actor.subject_id(), key, &digest)?
    {
        return Ok(ManagementOutcome {
            envelope: wrap_ok(request_id, result, mutation_receipt),
            mutated: false,
            upgrade_bootstrap_session: false,
        });
    }
    // Replay above returns the original receipt. A new transition must still
    // match the route reviewed before the independent decision.
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    {
        let approval_id = raw["security_references"]["approval_ids"][0].as_str().ok_or_else(denied)?;
        let approval = s.step_up.approvals.get(approval_id).ok_or_else(denied)?;
        if approval.id != approval_id || approval.intent.action != cmd || approval.intent.target_id != id {
            return Err(denied());
        }
        details::verified(s, approval, now)?;
    }
    let (mutation, receipt, control) = match cmd {
        COMMAND => {
            let (source, source_binding_id, expected_source_version, target_binding_id) =
                release_target(s, raw)?;
            // A stale destination could strand the bot after the irreversible release.
            let target = s.byob.bindings.get(&target_binding_id).ok_or_else(denied)?;
            let sealed = s
                .byob
                .custody_receipts
                .get(&target.custody_receipt_id)
                .ok_or_else(denied)?;
            let project = s
                .authority
                .projects
                .get(&target.project_id)
                .ok_or_else(denied)?;
            if source != tenant
                || target.staged_by != project.owner_subject_id
                || sealed.binding_id.as_ref() != Some(&target_binding_id)
                || sealed.view.tenant_id != target.project_id
                || sealed.view.bot_id != target.bot_id
                || sealed.view.actor_subject_id != target.staged_by
                || sealed.view.audience != target.audience
                || sealed.view.issued_at > now
                || now >= sealed.view.expires_at
            {
                return Err(denied());
            }
            (
                TransferMutation::Release {
                    source_binding_id,
                    expected_source_version,
                    target_binding_id,
                    expected_target_version: 1,
                },
                None,
                None,
            )
        }
        ACTIVATE => {
            let record = pending(s, id).ok_or_else(denied)?;
            let evidence = raw["input"]["verification_id"]
                .as_str()
                .ok_or_else(denied)?;
            let b = s.byob.bindings.get(id).ok_or_else(denied)?;
            if b.project_id != tenant
                || record.target_project_id != tenant
                || raw["expected_version"] != b.version
                || raw["input"]["intent"] != "BINDING"
            {
                return Err(denied());
            }
            let target = live_error(crate::byob::resources::evidence_target(
                &s.byob, evidence, 1,
            ))?;
            if target.binding_id != id || target.binding_version != b.version {
                return Err(denied());
            }
            let control = live_error(crate::byob::resources::load_control(
                &s.byob,
                &s.authority,
                actor,
                uow,
                evidence,
                1,
                &target,
                &provider.verifying_key(),
                clock.value(),
            ))?;
            let seal =
                live_error(custody.resolve(&b.custody_receipt_id, actor, uow, tenant, clock))?;
            (
                TransferMutation::Accept {
                    transfer_id: record.id.clone(),
                    expected_transfer_version: record.version,
                    control_evidence_id: evidence.into(),
                    expected_control_version: 1,
                },
                Some(seal),
                Some(control),
            )
        }
        _ => return Err(denied()),
    };
    let plan = live_error(transfer::plan_mutation(
        &s.byob,
        &s.authority,
        actor,
        uow,
        mutation,
        receipt.as_ref(),
        &provider.verifying_key(),
        clock,
    ))?;
    consume_native_management_assurance(s, actor, uow, clock, cmd, raw, mutation_receipt)?;
    let view = live_error(transfer::apply_plan(
        &mut s.byob,
        &s.authority,
        actor,
        uow,
        plan,
        receipt.as_ref(),
        &provider.verifying_key(),
        mutation_receipt,
        clock,
    ))?;
    if let Some(control) = control {
        let verified = live_error(crate::byob::resources::after_live_activation(
            control,
            &s.byob,
            &s.authority,
            actor,
            uow,
            clock.value(),
        ))?;
        live_error(crate::byob::resources::register_resource(
            &mut s.byob,
            &s.authority,
            actor,
            uow,
            verified,
            clock.value(),
        ))?;
        let resource = s.byob.bindings[id].primary_resource_id.clone();
        sync_native_resource_projection(s, tenant, &resource)?;
        s.management_ops.pending_byob_transfers.remove(id);
    } else {
        s.management_ops
            .pending_byob_transfers
            .insert(view.target_binding_id.clone());
    }
    let native = &s.byob.bindings[id];
    let m = &mut s.management_ops;
    let b = m.bindings.get_mut(id).ok_or_else(denied)?;
    b.binding_state = if cmd == COMMAND { "DISABLED" } else { "ACTIVE" }.into();
    b.version = native.version;
    b.binding_epoch = native.epoch;
    b.credential_epoch = native.credential_epoch;
    b.guard_assigned = false;
    b.guard_capable = cmd == ACTIVATE;
    b.external_state = "UNKNOWN".into();
    b.updated_at_secs = now;
    let context = ActorContext {
        subject_id: actor.subject_id(),
        session_id: actor.session_id(),
        purpose: "STANDARD",
        now_secs: now,
        session_expires_at_secs: actor.not_after().timestamp(),
        correlation_id: mutation_receipt,
    };
    let (local, reason) = if cmd == COMMAND {
        ("DISABLED", "BINDING_RELEASED")
    } else {
        ("ACTIVE", "BINDING_ACCEPTED")
    };
    let op = record_operation(
        m,
        tenant,
        Some(&native.primary_resource_id),
        cmd,
        &context,
        "SUCCEEDED",
        local,
        "UNKNOWN",
        None,
        "Local BYOB transfer transition.",
        reason,
    );
    let result = if cmd == COMMAND {
        json!({"binding_id":view.target_binding_id,"version":1,"state":"STAGED","operation_id":op,"source_version":native.version})
    } else {
        json!({"binding_id":id,"version":native.version,"state":"ACTIVE","operation_id":op,"intent":"BINDING"})
    };
    store_idempotency(m, cmd, actor.subject_id(), key, digest, result.clone());
    Ok(ManagementOutcome {
        envelope: wrap_ok(request_id, result, mutation_receipt),
        mutated: true,
        upgrade_bootstrap_session: false,
    })
}
