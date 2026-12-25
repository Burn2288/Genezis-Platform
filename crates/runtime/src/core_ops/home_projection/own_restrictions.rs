//! Self-only snapshot for an authenticated member. Never serialize the source
//! moderation record, free text, actor identities or execution references.
use super::*;
use crate::core_ops::entry::model::{EntryControlState, RestrictionState};

pub(super) fn attach(
    result: &mut Value,
    entry: Option<&EntryControlState>,
    authority: &AuthorityState,
    subject: Option<&str>,
    req: &WireHomeReadRequest,
    now: i64,
) {
    let (Some(entry), Some(subject)) = (entry, subject) else {
        return;
    };
    let tenant = &req.scope.tenant_id;
    let community = &req.input.community_id;
    if now <= 0
        || !is_valid_opaque_id(subject)
        || req.scope.resource_id.is_some()
        || result["community_id"].as_str() != Some(community.as_str())
        || !authority
            .projects
            .get(tenant)
            .is_some_and(|p| p.id == *tenant && p.status == ProjectStatus::Active)
        || !authority.membership(tenant, subject).is_some_and(|m| {
            m.status == Status::Active && m.subject_id == subject && m.project_id == *tenant
        })
    {
        return;
    }
    let mut items = Vec::new();
    for (id, r) in &entry.restrictions {
        if &r.id != id
            || !is_valid_opaque_id(id)
            || r.subject_id != subject
            || &r.tenant_id != tenant
            || r.state != RestrictionState::InForce
            || r.created_at_secs > now
            || r.expires_at_secs.is_some_and(|end| end <= now)
            || !is_valid_opaque_id(&r.resource_id)
            || !entry.resource_meta.get(&r.resource_id).is_some_and(|meta| {
                meta.resource_id == r.resource_id
                    && &meta.tenant_id == tenant
                    && meta.community_id.as_ref() == Some(community)
            })
        {
            continue;
        }
        let d = &r.dimensions;
        if d.join && d.send_messages && d.send_media {
            continue;
        }
        items.push(json!({
            "resource":r.resource_id, "until":r.expires_at_secs,
            "join_blocked":!d.join, "messages_blocked":!d.send_messages,
            "media_blocked":!d.send_media
        }));
    }
    result["own_restrictions"] = json!({
        "subject_id":subject, "tenant_id":tenant, "community_id":community,
        "checked_at":now, "items":items
    });
}
