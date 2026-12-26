//! FT analytics scope after live inbox resolution. This lookup grants no access.
use crate::{
    authority::model::{ProjectStatus, ResourceStatus},
    byob::model::BindingStatus,
    core_ops::{ft_projects, home_projection::HomeProjectState},
    event_inbox::shared::IngressCoordinates,
    mfa::MfaState,
};

pub(super) fn primary(state: &MfaState, pin: &IngressCoordinates) -> Option<String> {
    let tenant = &pin.project_id;
    let id = &pin.resource_id;
    let project = state.authority.projects.get(tenant)?;
    let resource = state.authority.resources.get(id)?;
    let home = state.ux_home.projects.get(tenant)?;
    let setup = home.resource_setup.as_ref()?;
    let cid = &home.community_id;
    let community = state.ux_home.communities.get(cid)?;
    let config = state.onboarding.communities.get(cid)?;
    if !ft_projects::is_personal_project(state, tenant)
        || project.id != *tenant || project.status != ProjectStatus::Active
        || resource.id != *id || resource.project_id != *tenant || resource.status != ResourceStatus::Active
        || home.project_id != *tenant || home.state != HomeProjectState::Active
        || cid.is_empty() || community.community_id != *cid || community.tenant_id != *tenant
        || setup.community_id != *cid || setup.primary_resource_id != *id
        || community.primary_resource_id.as_ref() != Some(id)
        || config.community_id != *cid || config.tenant_id != *tenant
        // Personal activation seeds onboarding before the group is registered.
        || config.primary_resource_id.as_ref().is_some_and(|other| other != id)
    {
        return None;
    }

    let mut groups = state
        .management_ops
        .resources
        .iter()
        .filter(|(_, r)| r.tenant_id == *tenant && r.role == "PRIMARY");
    let (key, group) = groups.next()?;
    let binding = state.byob.bindings.get(&pin.binding_id)?;
    let mirror = state.management_ops.bindings.get(&pin.binding_id)?;
    if groups.next().is_some()
        || key != id
        || group.resource_id != *id
        || group.community_id != *cid
        || group.resource_type != "GROUP"
        || !matches!(group.state.as_str(), "ACTIVE" | "VERIFIED")
        || group.provider_chat_id.as_ref() != Some(&pin.provider_chat_id)
        || group.version != setup.resource_version
        || group.is_administrator != Some(true)
        || group.evidence_id.as_deref().is_none_or(str::is_empty)
        // Refresh replaces the resource evidence, not the activation receipt.
        || (pin.resource_version == 1 && group.evidence_id != binding.control_evidence_id)
        || binding.status != BindingStatus::Active
        || binding.project_id != *tenant
        || binding.id != pin.binding_id
        || binding.primary_resource_id != *id
        || binding.ownership_epoch != project.ownership_epoch
        || mirror.binding_state != "ACTIVE"
        || mirror.binding_id != pin.binding_id
        || mirror.project_id != *tenant
        || mirror.primary_resource_id != *id
        || mirror.bot_id != pin.bot_id
        || mirror.version != pin.binding_version
        || mirror.binding_epoch != pin.binding_epoch
        || mirror.credential_epoch != pin.credential_epoch
        || mirror.custody_receipt_id != pin.custody_receipt_id
    {
        return None;
    }
    Some(cid.clone())
}
