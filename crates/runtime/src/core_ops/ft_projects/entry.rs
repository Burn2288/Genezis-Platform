//! Request-local FT owner read. Never populate the persisted entry ACL or metadata.
use crate::{
    authority::{
        model::{Action, ResourceStatus, Scope},
        policy,
    },
    byob::{
        model::BindingStatus,
        resources::{self, LiveResourceProvider, ResourceRecord},
    },
    core_ops::{
        entry::{
            EntryContext, EntryOutcome,
            model::{EntryError, ResourceEntryMeta, ResourceKind, TriState},
            operations,
        },
        home_projection,
    },
    identity::store::{DbUtc, IdentityUnitOfWork},
    mfa::{MfaState, shared::VerifiedActor},
};
use serde_json::Value;

fn denied() -> EntryError {
    EntryError::forbidden("ENTRY_ADMIN_VIEW_FORBIDDEN")
}

// Private fields bind the proof to exactly one state, request and caller.
pub(crate) struct OwnerRead<'a> {
    state: &'a MfaState,
    ctx: &'a EntryContext<'a>,
    request: &'a Value,
    meta: ResourceEntryMeta,
}
impl<'a> OwnerRead<'a> {
    pub(crate) fn into_parts(
        self,
    ) -> (
        &'a MfaState,
        &'a EntryContext<'a>,
        &'a Value,
        ResourceEntryMeta,
    ) {
        (self.state, self.ctx, self.request, self.meta)
    }
}

fn coordinates(request: &Value, tenant: &str) -> Result<String, EntryError> {
    let scope = &request["scope"];
    let input = &request["input"];
    if !tenant.starts_with("ft-project-")
        || scope["kind"] != "TENANT"
        || scope["tenant_id"] != tenant
        || input["view"] != "ADMIN"
    {
        return Err(denied());
    }
    let id = input["resource_id"]
        .as_str()
        .or_else(|| scope["resource_id"].as_str())
        .ok_or_else(denied)?;
    if id.is_empty() || scope["resource_id"].as_str().is_some_and(|r| r != id) {
        return Err(denied());
    }
    Ok(id.into())
}

pub(crate) fn read(
    state: &MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    provider: &LiveResourceProvider,
    ctx: &EntryContext<'_>,
    request: &Value,
) -> Result<EntryOutcome, EntryError> {
    let tenant = actor.tenant_id().ok_or_else(denied)?;
    let id = coordinates(request, tenant)?;
    let now = clock.value();
    if !uow.matches_binding(clock.binding())
        || actor.subject_id() != ctx.subject_id
        || actor.audience() != ctx.audience_bot_id
        || actor.bootstrap_nomination_id().is_some()
        || ctx.session_expires_at_secs <= now.timestamp()
    {
        return Err(denied());
    }
    let scope = Scope::Resource {
        project_id: tenant.into(),
        resource_id: id.clone(),
    };
    policy::authorize(
        &state.authority,
        actor,
        uow,
        Action::ModerationRestrict,
        &scope,
        now,
    )
    .map_err(|_| denied())?;
    let ctx = EntryContext {
        now_secs: now.timestamp(),
        ..ctx.clone()
    };
    let (record, evidence, community) = current(state, &ctx, tenant, &id)?;
    let kind =
        resources::observed_group_type(&state.byob, record, evidence, provider, actor, uow, now)
            .map_err(|_| denied())?;
    let meta = verified_metadata(state, record, community, kind, ctx.now_secs)?;
    operations::personal_projection(OwnerRead {
        state,
        ctx: &ctx,
        request,
        meta,
    })
}

pub(crate) fn current<'a>(
    s: &'a MfaState,
    ctx: &EntryContext<'_>,
    tenant: &str,
    id: &str,
) -> Result<(&'a ResourceRecord, &'a str, &'a str), EntryError> {
    let now = ctx.now_secs;
    super::verify_personal(s, ctx.subject_id, tenant, ctx.audience_bot_id, now)
        .map_err(|_| denied())?;
    let scope = Scope::Resource {
        project_id: tenant.into(),
        resource_id: id.into(),
    };
    if !home_projection::subject_has_action(
        &s.authority,
        ctx.subject_id,
        &scope,
        Action::ModerationRestrict,
        now,
    ) {
        return Err(denied());
    }
    bound_resource(s, ctx.subject_id, ctx.audience_bot_id, now, tenant, id)
}

// The self view shares resource verification with ADMIN, never its action grant.
fn bound_resource<'a>(
    s: &'a MfaState, subject: &str, audience: &str, now: i64, tenant: &str, id: &str,
) -> Result<(&'a ResourceRecord, &'a str, &'a str), EntryError> {
    let home = &s.ux_home.projects[tenant];
    let setup = home.resource_setup.as_ref().ok_or_else(denied)?;
    let cid = &home.community_id;
    let a = s.authority.resources.get(id).ok_or_else(denied)?;
    let m = s.management_ops.resources.get(id).ok_or_else(denied)?;
    let evidence = m.evidence_id.as_deref().ok_or_else(denied)?;
    if setup.primary_resource_id != id
        || setup.community_id != *cid
        || setup.resource_version != m.version
        || s.ux_home.communities[cid].primary_resource_id.as_deref() != Some(id)
        || a.id != id
        || a.project_id != tenant
        || a.status != ResourceStatus::Active
        || m.tenant_id != tenant
        || m.resource_id != id
        || m.community_id != *cid
        || m.role != "PRIMARY"
        || m.resource_type != "GROUP"
        || !matches!(m.state.as_str(), "ACTIVE" | "VERIFIED")
        || s.management_ops
            .resources
            .values()
            .filter(|r| r.tenant_id == tenant && r.role == "PRIMARY")
            .count()
            != 1
    {
        return Err(denied());
    }
    s.byob.validate_bindings().map_err(|_| denied())?;
    let r = s.byob.resources.records.get(id).ok_or_else(denied)?;
    let t = &r.target;
    let b = s.byob.bindings.get(&t.binding_id).ok_or_else(denied)?;
    let mirror = s
        .management_ops
        .bindings
        .get(&t.binding_id)
        .ok_or_else(denied)?;
    if r.observed_at > now
        || now >= r.control_expires_at
        || !r.rights.is_administrator
        || r.controller_subject_id != subject
        || r.audience != audience
        || subject.strip_prefix("subj-tg-") != Some(r.provider_actor_id.as_str())
        || r.provider_chat_id
            .parse::<i64>()
            .ok()
            .is_none_or(|i| i >= 0 || i.to_string() != r.provider_chat_id)
        || m.provider_chat_id.as_ref() != Some(&r.provider_chat_id)
        || m.is_administrator != Some(true)
        || m.can_invite_users != Some(r.rights.can_invite_users)
        || t.resource_id != id
        || t.project_id != tenant
        || t.bot_id != b.bot_id
        || t.binding_version != b.version
        || t.binding_epoch != b.epoch
        || b.status != BindingStatus::Active
        || b.project_id != tenant
        || b.primary_resource_id != id
        || b.ownership_epoch != s.authority.projects[tenant].ownership_epoch
        || b.audience != r.audience
        || mirror.binding_id != b.id
        || mirror.project_id != tenant
        || mirror.primary_resource_id != id
        || mirror.binding_state != "ACTIVE"
        || mirror.bot_id != b.bot_id
        || mirror.version != b.version
        || mirror.binding_epoch != b.epoch
        || mirror.credential_epoch != b.credential_epoch
        || mirror.custody_receipt_id != b.custody_receipt_id
    {
        return Err(denied());
    }
    if s.entry
        .policies
        .get(id)
        .is_some_and(|p| p.tenant_id != tenant || p.community_id != *cid || p.resource_id != id)
        || s.entry.resource_meta.get(id).is_some_and(|p| {
            p.tenant_id != tenant || p.resource_id != id || p.community_id.as_ref() != Some(cid)
        })
    {
        return Err(denied());
    }
    // Episode and submission references are independently keyed. Reject
    // inconsistent links before the shared reader follows any of them.
    for ep in s
        .entry
        .episodes
        .values()
        .filter(|ep| ep.tenant_id == tenant && ep.resource_id == id)
    {
        if ep.community_id != *cid
            || ep
                .submission_id
                .as_ref()
                .and_then(|key| s.onboarding.submissions.get(key))
                .is_some_and(|sub| {
                    sub.tenant_id != tenant
                        || sub.community_id != *cid
                        || sub.subject_id != ep.subject_id
                })
        {
            return Err(denied());
        }
    }
    if s.entry
        .guard_queries
        .values()
        .any(|q| q.tenant_id == tenant && q.resource_id == id && q.community_id != *cid)
        || s.entry
            .reminders
            .values()
            .any(|r| r.tenant_id == tenant && r.resource_id == id && r.community_id != *cid)
    {
        return Err(denied());
    }
    Ok((r, evidence, cid))
}

/// Only narrow the existing CR-03 self snapshot. Missing means unverified.
pub(crate) fn guard_own_restrictions(
    state: &MfaState,
    personal: Option<&(VerifiedActor, DbUtc)>,
    uow: &IdentityUnitOfWork,
    provider: Option<&LiveResourceProvider>,
    result: &mut Value,
) {
    let Some(snapshot) = result.get("own_restrictions") else { return };
    let verified = personal.and_then(|(actor, clock)| {
        let tenant = actor.tenant_id()?;
        let now = clock.value();
        if !actor.matches_uow(uow) || !uow.matches_binding(clock.binding())
            || actor.bootstrap_nomination_id().is_some() || actor.ensure_current(now).is_err()
        {
            return None;
        }
        let (record, evidence) = own_resource(
            state, actor.subject_id(), actor.audience(), now.timestamp(), tenant, snapshot,
        )?;
        resources::observed_group_type(
            &state.byob, record, evidence, provider?, actor, uow, now,
        ).ok()
    });
    if verified.is_none() {
        if let Some(fields) = result.as_object_mut() {
            fields.remove("own_restrictions");
        }
    }
}

fn own_resource<'a>(
    state: &'a MfaState, subject: &str, audience: &str, now: i64, tenant: &str, snapshot: &Value,
) -> Option<(&'a ResourceRecord, &'a str)> {
    super::verify_personal(state, subject, tenant, audience, now).ok()?;
    let home = state.ux_home.projects.get(tenant)?;
    let id = &home.resource_setup.as_ref()?.primary_resource_id;
    if snapshot["subject_id"] != subject || snapshot["tenant_id"] != tenant
        || snapshot["community_id"] != home.community_id
        || snapshot["items"].as_array()?.iter().any(|item| item["resource"] != *id)
        || state.entry.resource_meta.get(id)?.degraded
    {
        return None;
    }
    let (record, evidence, _) = bound_resource(state, subject, audience, now, tenant, id).ok()?;
    Some((record, evidence))
}

pub(crate) fn verified_metadata(
    state: &MfaState, record: &ResourceRecord, community: &str, kind: &str, now: i64,
) -> Result<ResourceEntryMeta, EntryError> {
    let mut meta = metadata(record, community, kind)?;
    // Both read and CONFIGURE call current() and observed_group_type()
    // first. The latter verifies the signature and compares the entire record.
    if let Some(existing) = state.entry.resource_meta.get(&meta.resource_id) {
        meta.degraded = existing.degraded;
        meta.degraded_reason = existing.degraded_reason.clone();
    }
    if kind != "supergroup" || !meta.bot_is_admin || !meta.can_invite_users
        || record.observed_at > now || now >= record.control_expires_at
    {
        return Ok(meta);
    }
    let Some(guard) = record.guard else { return Ok(meta) };
    let tri = |fact| match fact {
        Some(true) => TriState::True,
        Some(false) => TriState::False,
        None => TriState::Unknown,
    };
    meta.guard_capable = tri(guard.capable);
    meta.guard_assigned = tri(guard.assigned);
    if guard.assigned == Some(true) {
        meta.guard_bot_id = Some(record.target.bot_id.clone());
        meta.guard_last_verified_at = Some(record.observed_at);
        if guard.capable == Some(true)
            && matches!(meta.degraded_reason.as_deref(), Some("MISSING_GUARD" | "BOT_RIGHTS_LOST"))
        {
            meta.degraded = false;
            meta.degraded_reason = None;
        }
    }
    Ok(meta)
}

fn metadata(
    r: &ResourceRecord,
    community: &str,
    kind: &str,
) -> Result<ResourceEntryMeta, EntryError> {
    let resource_kind = match kind {
        "group" => ResourceKind::BasicGroup,
        "supergroup" => ResourceKind::Supergroup,
        _ => return Err(denied()),
    };
    Ok(ResourceEntryMeta {
        resource_id: r.target.resource_id.clone(),
        tenant_id: r.target.project_id.clone(),
        community_id: Some(community.into()),
        resource_kind,
        bot_is_admin: r.rights.is_administrator,
        can_invite_users: r.rights.can_invite_users,
        can_restrict_members: r.rights.can_restrict_members,
        guard_capable: TriState::Unknown,
        guard_assigned: TriState::Unknown,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::model::Resource;
    use crate::core_ops::{
        ft_projects::{Command, apply, personal},
        home_projection::ResourceSetupRecord,
    };
    use serde_json::json;
    const OWNER: &str = "subj-tg-42";
    const RID: &str = "primary";
    fn ctx() -> EntryContext<'static> {
        EntryContext {
            subject_id: OWNER,
            session_id: "parent",
            session_purpose: "STANDARD",
            session_expires_at_secs: 400,
            audience_bot_id: "bot-1",
            locale: "ru",
            correlation_id: "test",
            now_secs: 20,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }
    fn fixture() -> (MfaState, String) {
        let mut s = MfaState::default();
        let (v, _) = apply(
            &mut s,
            OWNER,
            Command::Create {
                name: "Test".into(),
                description: String::new(),
                expected_version: 0,
                idempotency_key: "first".into(),
            },
            10,
        )
        .unwrap();
        let id = v["created_project_id"].as_str().unwrap().to_owned();
        personal::remember_creation(&mut s, &id, OWNER, "session-42", "bot-1", 10).unwrap();
        personal::activate_personal(&mut s, OWNER, &id, 1, 11).unwrap();
        assert!(current(&s, &ctx(), &id, RID).is_err());
        let h = s.ux_home.projects.get_mut(&id).unwrap();
        let cid = h.community_id.clone();
        h.resource_setup = Some(ResourceSetupRecord {
            community_id: cid.clone(),
            community_version: 1,
            primary_resource_id: RID.into(),
            resource_version: 2,
        });
        s.ux_home
            .communities
            .get_mut(&cid)
            .unwrap()
            .primary_resource_id = Some(RID.into());
        s.authority.resources.insert(
            RID.into(),
            Resource {
                id: RID.into(),
                project_id: id.clone(),
                version: 2,
                status: ResourceStatus::Active,
            },
        );
        s.management_ops.resources.insert(RID.into(),serde_json::from_value(json!({
            "resource_id":RID,"tenant_id":id,"community_id":cid,"name":"Test","resource_type":"GROUP","kind":"UNVERIFIED_TELEGRAM",
            "role":"PRIMARY","state":"ACTIVE","provider_chat_id":"-123","can_invite_users":true,"is_administrator":true,
            "evidence_id":"evidence","guard_capability":"CAPABLE","guard_assignment":"UNASSIGNED",
            "version":2,"created_at_secs":12,"updated_at_secs":15
        })).unwrap());
        s.byob.bindings.insert("binding".into(),serde_json::from_value(json!({
            "id":"binding","project_id":id,"bot_id":"bot","primary_resource_id":RID,"version":2,"epoch":1,
            "status":"ACTIVE","custody_receipt_id":"receipt","staged_by":OWNER,"audience":"bot-1",
            "ownership_epoch":1,"created_at":13,"activated_at":15,"control_evidence_id":"evidence"
        })).unwrap());
        s.management_ops.bindings.insert("binding".into(),serde_json::from_value(json!({
            "binding_id":"binding","project_id":id,"bot_id":"bot","primary_resource_id":RID,
            "custody_receipt_id":"receipt","binding_state":"ACTIVE","binding_epoch":1,"credential_epoch":1,
            "version":2,"rights":["is_administrator","can_invite_users"],"guard_capable":true,"guard_assigned":false,
            "external_state":"OBSERVED_ONLY","created_at_secs":13,"updated_at_secs":15
        })).unwrap());
        s.byob.resources.records.insert(RID.into(),serde_json::from_value(json!({
            "target":{"project_id":id,"binding_id":"binding","binding_version":2,"binding_epoch":1,
                "bot_id":"bot","resource_id":RID,"resource_version":0},
            "version":1,"provider_chat_id":"-123","provider_actor_id":"42","controller_subject_id":OWNER,
            "audience":"bot-1","rights":{"is_administrator":true,"can_invite_users":true,
                "can_restrict_members":false,"can_delete_messages":false,"can_post_messages":false},
            "observed_at":14,"control_expires_at":314
        })).unwrap());
        (s, id)
    }
    #[test]
    fn primary_catalog_is_private_scoped_and_does_not_issue_access() {
        let (mut state, tenant) = fixture();
        let grants = state.spaces.grants.clone();
        crate::core_ops::ft_projects::catalog_primary(&mut state, "binding").unwrap();
        let row = &state.spaces.resources[RID];
        assert_eq!(row.tenant_id, tenant);
        assert_eq!(row.acl_scope, "PRIVATE_RESOURCE");
        assert_eq!(state.spaces.grants, grants);
        state.spaces.resources.get_mut(RID).unwrap().tenant_id = "other".into();
        assert!(crate::core_ops::ft_projects::catalog_primary(&mut state, "binding").is_err());
        assert_eq!(state.spaces.resources[RID].tenant_id, "other");
    }

    #[test]
    fn signed_guard_facts_follow_the_current_bot_and_do_not_latch() {
        use crate::byob::resources::GuardObservation;
        let (mut s, id) = fixture();
        let (r, _, cid) = current(&s, &ctx(), &id, RID).unwrap();
        let mut record = r.clone();
        let cid = cid.to_owned();
        record.target.bot_id = "42".into();
        let me = json!({"id":42,"is_bot":true,"supports_join_request_queries":true});
        let mut chat = json!({"id":-123,"type":"supergroup","guard_bot":{"id":42,"is_bot":true}});
        record.guard = GuardObservation::from_results(&me, &chat, 42, -123);
        let meta = verified_metadata(&s, &record, &cid, "supergroup", 20).unwrap();
        assert_eq!(meta.guard_bot_id.as_deref(), Some("42"));
        assert_eq!(meta.guard_capable, TriState::True);
        assert_eq!(meta.guard_assigned, TriState::True);
        assert_eq!(meta.guard_last_verified_at, Some(record.observed_at));
        s.entry.resource_meta.insert(RID.into(), meta);
        assert_eq!(verified_metadata(&s, &record, &cid, "supergroup", 314).unwrap().guard_assigned, TriState::Unknown);
        assert!(GuardObservation::from_results(&me, &chat, 43, -123).is_none());
        assert!(GuardObservation::from_results(&me, &chat, 42, -124).is_none());
        for (value, expected) in [
            (json!({"id":43,"is_bot":true}), TriState::False),
            (Value::Null, TriState::Unknown),
        ] {
            chat["guard_bot"] = value;
            record.guard = GuardObservation::from_results(&me, &chat, 42, -123);
            let next = verified_metadata(&s, &record, &cid, "supergroup", 20).unwrap();
            assert_eq!(next.guard_assigned, expected);
            assert!(next.guard_bot_id.is_none() && next.guard_last_verified_at.is_none());
        }
    }

    #[test]
    fn own_restrictions_require_current_binding() {
        let (mut s, id) = fixture();
        let cid = s.ux_home.projects[&id].community_id.clone();
        let snapshot = json!({"subject_id":OWNER,"tenant_id":id,"community_id":cid,"items":[]});
        let allowed = |s: &MfaState, value: &Value| {
            own_resource(s, OWNER, "bot-1", 20, &id, value).is_some()
        };
        assert!(!allowed(&s, &snapshot));
        let meta = metadata(&s.byob.resources.records[RID], &cid, "group").unwrap();
        s.entry.resource_meta.insert(RID.into(), meta);
        assert!(allowed(&s, &snapshot));
        let mut foreign = snapshot.clone();
        foreign["subject_id"] = json!("other");
        assert!(!allowed(&s, &foreign));
        s.byob.bindings.clear();
        assert!(!allowed(&s, &snapshot));
        s.ux_home.projects.get_mut(&id).unwrap().resource_setup = None;
        assert!(!allowed(&s, &snapshot));
    }

    #[test]
    fn owner_projection_is_read_only_and_scoped() {
        let (s, id) = fixture();
        let ctx = ctx();
        let before = serde_json::to_vec(&s).unwrap();
        let (r, _, cid) = current(&s, &ctx, &id, RID).unwrap();
        assert!(metadata(r, cid, "channel").is_err());
        let request = json!({"request_id":"read","scope":{"kind":"TENANT","tenant_id":id},"input":{"resource_id":RID,"view":"ADMIN"}});
        assert_eq!(coordinates(&request, &id).unwrap(), RID);
        let meta = metadata(r, cid, "group").unwrap();
        let out = operations::personal_projection(OwnerRead {
            state: &s,
            ctx: &ctx,
            request: &request,
            meta,
        })
        .unwrap();
        assert!(!out.mutated);
        let result = &out.envelope["result"];
        assert_eq!(result["view"], "ADMIN");
        assert_eq!(result["resource"]["resource_kind"], "BASIC_GROUP");
        assert_eq!(result["resource"]["guard_assigned"], "UNKNOWN");
        assert_eq!(result["resource"]["can_invite_users"], true);
        assert_eq!(result["resource"]["can_restrict_members"], false);
        let settings = &result["entry_settings"];
        assert_eq!(settings["observation"], json!({
            "resource_id": RID, "observed_at": 14, "expires_at": 314, "server_time": 20
        }));
        assert_eq!(settings["strict_available"], false);
        assert_eq!(settings["strict_blockers"], json!(["SUPERGROUP", "GUARD_CAPABLE", "GUARD_ASSIGNED"]));
        let mut mismatched = metadata(r, cid, "supergroup").unwrap();
        mismatched.can_restrict_members = true;
        let rejected = operations::personal_projection(OwnerRead {
            state: &s, ctx: &ctx, request: &request, meta: mismatched,
        }).unwrap();
        assert_eq!(rejected.envelope["result"]["entry_settings"]["blocked"], "OBSERVATION");
        assert_eq!(result["permitted_actions"], json!([]));
        assert!(result["policy"].is_null());
        assert!(
            operations::handle_entry_projection(
                &s.authority,
                &s.management_ops,
                &s.onboarding,
                &s.entry,
                &ctx,
                &request
            )
            .is_err()
        );
        assert_eq!(before, serde_json::to_vec(&s).unwrap());
    }
    #[test]
    fn require_current_owner_resource_and_grant() {
        let (mut s, id) = fixture();
        let ctx = ctx();
        assert!(
            current(
                &s,
                &EntryContext {
                    subject_id: "subj-tg-43",
                    ..ctx.clone()
                },
                &id,
                RID
            )
            .is_err()
        );
        assert!(current(&s, &ctx, &id, "other").is_err());
        for now_secs in [13, 314] {
            assert!(
                current(
                    &s,
                    &EntryContext {
                        now_secs,
                        ..ctx.clone()
                    },
                    &id,
                    RID
                )
                .is_err()
            );
        }
        let request = json!({"scope":{"kind":"TENANT","tenant_id":id,"resource_id":"other"},"input":{"resource_id":RID,"view":"ADMIN"}});
        assert!(coordinates(&request, &id).is_err());
        assert!(coordinates(&request, "ft-project-other").is_err());
        s.authority
            .grants
            .values_mut()
            .next()
            .unwrap()
            .actions
            .remove(&Action::ModerationRestrict);
        assert!(current(&s, &ctx, &id, RID).is_err());
    }
    #[test]
    fn group_evidence_and_legacy_claims() {
        let (s, id) = fixture();
        let (record, _, _) = current(&s, &ctx(), &id, RID).unwrap();
        resources::check_entry_evidence_fixture(record);
    }

    #[test]
    fn reject_mismatched_links() {
        let (mut s, id) = fixture();
        s.byob.bindings.get_mut("binding").unwrap().epoch += 1;
        assert!(current(&s, &ctx(), &id, RID).is_err());
        let (mut s, id) = fixture();
        s.management_ops
            .resources
            .get_mut(RID)
            .unwrap()
            .community_id = "other".into();
        assert!(current(&s, &ctx(), &id, RID).is_err());
        let (mut s, id) = fixture();
        s.management_ops.resources.get_mut(RID).unwrap().role = "SECONDARY".into();
        assert!(current(&s, &ctx(), &id, RID).is_err());
    }
}
