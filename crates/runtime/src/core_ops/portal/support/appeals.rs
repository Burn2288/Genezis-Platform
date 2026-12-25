//! Only an active entry restriction, bound to a resource in the current
//! community, is evidence for an appeal. The portal stores the review link.
use super::super::model::AppealableRestrictionRecord;
use super::*;
use crate::core_ops::entry::model::{EntryControlState, RestrictionState};

pub(super) fn active(
    entry: &EntryControlState,
    tenant: &str,
    community: &str,
    subject: &str,
    id: &str,
    now: i64,
) -> Option<AppealableRestrictionRecord> {
    let r = entry.restrictions.get(id)?;
    let meta = entry.resource_meta.get(&r.resource_id)?;
    if r.id != id
        || !is_valid_opaque_id(id)
        || r.tenant_id != tenant
        || r.subject_id != subject
        || meta.tenant_id != tenant
        || meta.resource_id != r.resource_id
        || meta.community_id.as_deref() != Some(community)
        || r.state != RestrictionState::InForce
        || r.created_at_secs > now
        || r.expires_at_secs.is_some_and(|until| until <= now)
        || (r.dimensions.join && r.dimensions.send_messages && r.dimensions.send_media)
    {
        return None;
    }
    Some(AppealableRestrictionRecord {
        restriction_id: r.id.clone(),
        tenant_id: tenant.into(),
        community_id: community.into(),
        resource_id: r.resource_id.clone(),
        subject_id: subject.into(),
        kind: r.cause.as_str().into(),
        status: RestrictionStatus::Active,
        reason_code: r.reason_class.clone(),
        appeal_ticket_id: None,
        version: r.version,
        created_at_secs: r.created_at_secs,
        updated_at_secs: r.updated_at_secs,
    })
}

pub(super) fn project(
    entry: &EntryControlState,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    data: &mut Value,
) {
    let (Some(tenant), Some(community)) =
        (data["tenant_id"].as_str(), data["community_id"].as_str())
    else {
        return;
    };
    let rows: Vec<_> = entry
        .restrictions
        .keys()
        .filter_map(|id| {
            let mut r = active(entry, tenant, community, ctx.subject_id, id, ctx.now_secs)?;
            if let Some(link) = portal.appealable_restrictions.get(id) {
                if link.subject_id != ctx.subject_id
                    || link.tenant_id != tenant
                    || link.community_id != community
                    || link.resource_id != r.resource_id
                    || link.status != RestrictionStatus::Active
                {
                    return None;
                }
                r.appeal_ticket_id = link.appeal_ticket_id.clone();
            }
            Some(appealable_restriction_to_wire(&r))
        })
        .collect();
    data["appealable_restrictions"] = Value::Array(rows);
    if let Some(tickets) = data["tickets"].as_array_mut() {
        for t in tickets {
            category(portal, t);
        }
    }
}

// Materialize the portal link only for a validated creation. A denied write
// must not leave a restriction in the caller's aggregate.
pub(super) fn create(
    entry: &EntryControlState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req: &Value,
    dispatch: impl FnOnce(&mut PortalState) -> Result<PortalOutcome, PortalError>,
) -> Result<PortalOutcome, PortalError> {
    if req["input"]["kind"] != "APPEAL" {
        return dispatch(portal);
    }
    let missing = || PortalError::not_found("RESTRICTION_NOT_FOUND");
    let id = req["input"]["restriction_id"]
        .as_str()
        .ok_or_else(missing)?;
    let tenant = req["scope"]["tenant_id"].as_str().ok_or_else(missing)?;
    let community = req["input"]["community_id"].as_str().ok_or_else(missing)?;
    let row =
        active(entry, tenant, community, ctx.subject_id, id, ctx.now_secs).ok_or_else(missing)?;
    if let Some(old) = portal.appealable_restrictions.get(id) {
        if old.resource_id != row.resource_id {
            return Err(missing());
        }
        return dispatch(portal);
    }
    portal.appealable_restrictions.insert(id.into(), row);
    let outcome = dispatch(portal);
    if !matches!(&outcome,Ok(o) if o.mutated) {
        portal.appealable_restrictions.remove(id);
    }
    outcome
}

// PortalState has two storage kinds. Persist the third category as an explicit
// creation fact in the same transaction, never infer it from the title.
pub(super) const CATEGORY: &str = "TicketCreated.v1";
pub(super) fn category(p: &PortalState, t: &mut Value) {
    if t["kind"] == "GENERAL"
        && p.audit_log.iter().any(|a| {
            a.command_id == CATEGORY
                && a.outcome_state == "COMPLAINT"
                && t["tenant_id"] == a.tenant_id
                && t["ticket_id"] == a.target_id
                && t["author_subject_id"] == a.actor_id
        })
    {
        t["kind"] = json!("COMPLAINT");
    }
}

#[test]
fn eligibility_requires_current_owned_entry_and_resource() {
    use crate::core_ops::entry::model::{ModerationRestrictionRecord, ResourceEntryMeta};
    let mut entry = EntryControlState::default();
    entry.restrictions.insert(
        "r".into(),
        ModerationRestrictionRecord {
            id: "r".into(),
            tenant_id: "p".into(),
            resource_id: "g".into(),
            subject_id: "author".into(),
            created_at_secs: 10,
            expires_at_secs: Some(20),
            state: RestrictionState::InForce,
            ..Default::default()
        },
    );
    let visible = |entry: &EntryControlState, subject, now| {
        active(entry, "p", "home", subject, "r", now).is_some()
    };
    assert!(!visible(&entry, "author", 11));
    entry.resource_meta.insert(
        "g".into(),
        ResourceEntryMeta {
            tenant_id: "p".into(),
            resource_id: "g".into(),
            community_id: Some("home".into()),
            ..Default::default()
        },
    );
    assert!(visible(&entry, "author", 19));
    assert!(!visible(&entry, "other", 19));
    assert!(!visible(&entry, "author", 20));
    assert!(active(&entry, "p", "other", "author", "r", 19).is_none());
    entry.restrictions.get_mut("r").unwrap().state = RestrictionState::Lifted;
    assert!(!visible(&entry, "author", 19));
}
