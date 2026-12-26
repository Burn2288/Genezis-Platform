//! ST-110 only. Persist the addressed binding and a consistency check, never
//! the request, proof, custody material or a directory of other projects.
use super::*;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReviewLink {
    destination_binding: String,
    snapshot: String,
}

type R<T> = Result<T, ManagementError>;

/// Call immediately after request_approval, before committing the locked UOW.
/// Ordinary activations and non-transfer actions do not use this projection.
pub(crate) fn remember(
    state: &mut MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    approval_id: &str,
    request: &Value,
) -> R<()> {
    let approval = state.step_up.approvals.get(approval_id).ok_or_else(denied)?;
    let intent = &approval.intent;
    if intent.action != COMMAND
        && !(intent.action == ACTIVATE && pending(state, &intent.target_id).is_some())
    {
        return Ok(());
    }
    // Use the original canonicalizer, including resolved_target or release.
    let (checked, _) = native_management_intent(state, actor, uow, clock, &intent.action, request)?;
    if checked != *intent || approval.issued_at != clock.value() {
        return Err(denied());
    }
    capture(state, approval_id, request)
}

pub(super) fn capture(state: &mut MfaState, approval_id: &str, request: &Value) -> R<()> {
    let a = state.step_up.approvals.get(approval_id).ok_or_else(denied)?;
    if a.id != approval_id
        || a.state != StepUpApprovalStatus::Pending
        || a.approver_subject_id.as_ref().is_none_or(|s| s == &a.intent.actor.subject_id)
        || state.management_ops.byob_review_links.contains_key(&a.id)
    {
        return Err(denied());
    }
    let destination_binding = match a.intent.action.as_str() {
        COMMAND => release_target(state, request)?.3,
        ACTIVATE => a.intent.target_id.clone(),
        _ => return Err(denied()),
    };
    let (snapshot, _, _) = snapshot(state, a, &destination_binding, a.issued_at.timestamp())?;
    state.management_ops.byob_review_links.insert(
        a.id.clone(), ReviewLink { destination_binding, snapshot },
    );
    Ok(())
}

pub(super) fn verified<'a>(
    state: &'a MfaState, a: &StepUpApprovalRow, now: i64,
) -> R<(&'a str, &'a str)> {
    let link = state.management_ops.byob_review_links.get(&a.id).ok_or_else(denied)?;
    let (actual, source, destination) = snapshot(state, a, &link.destination_binding, now)?;
    if actual != link.snapshot {
        return Err(denied());
    }
    Ok((source, destination))
}

fn binding<'a>(state: &'a MfaState, id: &str, status: &str) -> R<&'a ByobBotBinding> {
    let b = state.byob.bindings.get(id).ok_or_else(denied)?;
    let row = state.management_ops.bindings.get(id).ok_or_else(denied)?;
    let project = state.authority.projects.get(&b.project_id).ok_or_else(denied)?;
    if b.id != id || !is_valid_opaque_id(id) || !is_valid_opaque_id(&b.bot_id)
        || !b.project_id.starts_with("ft-project-") || !is_valid_opaque_id(&b.project_id)
        || project.id != b.project_id || project.status != ProjectStatus::Active
        || project.ownership_epoch != b.ownership_epoch || b.ownership_epoch == 0
        || row.binding_id != id || row.project_id != b.project_id || row.bot_id != b.bot_id
        || row.binding_state != status || row.version != b.version || b.version == 0
        || row.binding_epoch != b.epoch || row.credential_epoch != b.credential_epoch
        || row.primary_resource_id != b.primary_resource_id
        || row.custody_receipt_id != b.custody_receipt_id
    {
        return Err(denied());
    }
    Ok(b)
}

fn snapshot<'a>(
    state: &'a MfaState, a: &StepUpApprovalRow, destination_id: &str, now: i64,
) -> R<(String, &'a str, &'a str)> {
    let i = &a.intent;
    let StepUpIntentScope::Tenant { tenant_id } = &i.actor.scope else { return Err(denied()) };
    let dst = binding(state, destination_id, "STAGED")?;
    if dst.status != ByobBindingStatus::Staged
        || dst.staged_by != state.authority.projects[&dst.project_id].owner_subject_id
    {
        return Err(denied());
    }
    let (src, release, addressed) = match i.action.as_str() {
        COMMAND => {
            let src = binding(state, &i.target_id, "ACTIVE")?;
            if src.status != ByobBindingStatus::Active
                || staged_target(state, &src.bot_id, &dst.project_id)? != destination_id
            {
                return Err(denied());
            }
            (src, None, src)
        }
        ACTIVATE if i.target_id == destination_id => {
            let t = pending(state, destination_id).ok_or_else(denied)?;
            let src = binding(state, &t.source_binding_id, "DISABLED")?;
            if src.status != ByobBindingStatus::Disabled || t.source_project_id != src.project_id
                || t.target_project_id != dst.project_id || t.bot_id != dst.bot_id
                || t.source_binding_version != src.version || t.target_binding_version != dst.version
                || t.source_binding_epoch != src.epoch || t.source_credential_epoch != src.credential_epoch
                || t.source_ownership_epoch != src.ownership_epoch || t.target_ownership_epoch != dst.ownership_epoch
                || t.source_owner_id != state.authority.projects[&src.project_id].owner_subject_id
                || t.released_at > a.issued_at.timestamp() || now >= t.expires_at
            {
                return Err(denied());
            }
            (src, Some(t), dst)
        }
        _ => return Err(denied()),
    };
    if src.project_id == dst.project_id || src.bot_id != dst.bot_id
        || addressed.project_id != *tenant_id || addressed.audience != i.actor.audience
        || i.target_version != positive_u64(addressed.version)
        || state.authority.projects[tenant_id].owner_subject_id != i.actor.subject_id
    {
        return Err(denied());
    }
    // Exclude approval status and decision fields: the same route must still
    // match after approval. This checksum is separate from the CR-14 digest.
    let bytes = serde_json::to_vec(&(
        &a.id, i, &a.approver_subject_id, a.issued_at, src, dst, release,
    )).map_err(|_| denied())?;
    Ok((sha256_domain_hex(b"BYOB-REVIEW-V1", &bytes), &src.project_id, &dst.project_id))
}
