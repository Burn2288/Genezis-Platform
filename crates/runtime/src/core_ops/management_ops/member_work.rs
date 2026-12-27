//! A work leaf is not a second membership. Pin the original accepted invitation,
//! membership, ticket leaf and owner root at confirmation, issue and acceptance.
use super::*;

fn denied() -> ManagementError {
    ManagementError::forbidden("FT_MEMBER_WORK_DENIED")
}

fn work_caps(caps: &[String]) -> bool {
    matches!(caps, [a] if a == "team.read" || a == "project.read")
        || matches!(caps, [a,b] if a == "project.read" && b == "team.read")
}

pub(super) fn source<'a>(
    mgmt: &'a ManagementOpsState,
    tenant: &str,
    grant: &CapabilityGrant,
) -> Option<&'a str> {
    mgmt.invitations
        .values()
        .find(|i| {
            i.work_grant_id.as_deref() == Some(&grant.id)
                && i.work_base.is_some()
                && i.state == "ACCEPTED"
                && i.revoked_grant_id.is_none()
                && i.revoked_at_secs.is_none()
                && i.project_id == tenant
                && i.recipient_subject_id == grant.subject_id
                && i.role_label == "MEMBER"
                && i.resource_id.is_none()
                && work_caps(&i.capabilities)
        })
        .map(|i| i.id.as_str())
}

pub(super) fn pin(
    auth: &AuthorityState,
    team: &ProjectTeamState,
    mgmt: &ManagementOpsState,
    tenant: &str,
    subject: &str,
    owner: &str,
    audience: &str,
    now: i64,
    role: &str,
    resource: Option<&str>,
    caps: &[String],
    excluding: Option<&str>,
) -> Result<Option<String>, ManagementError> {
    if !auth
        .memberships
        .values()
        .any(|m| m.project_id == tenant && m.subject_id == subject && m.status == Status::Active)
    {
        return Ok(None);
    }
    if !cfg!(all(feature = "ft-provisioning", target_os = "linux"))
        || !tenant.starts_with("ft-project-")
        || owner == subject
        || role != "MEMBER"
        || resource.is_some()
        || !work_caps(caps)
    {
        return Err(denied());
    }
    let project = auth.projects.get(tenant).ok_or_else(denied)?;
    let member = auth.membership(tenant, subject).ok_or_else(denied)?;
    let local = team.members.get(&member.id).ok_or_else(denied)?;
    let id = local.source_invitation_id.as_ref().ok_or_else(denied)?;
    let inv = team.invitations.get(id).ok_or_else(denied)?;
    let row = mgmt.invitations.get(id).ok_or_else(denied)?;
    let parent = auth.grants.get(&inv.parent_grant_id).ok_or_else(denied)?;
    let mut grants = auth.grants.iter().filter(|(key, g)| {
        g.scope.project_id() == tenant
            && g.subject_id == subject
            && g.status == Status::Active
            && Some(key.as_str()) != excluding
    });
    let (gid, base) = grants.next().ok_or_else(denied)?;
    let metadata = mgmt
        .member_capabilities
        .get(&ManagementOpsState::member_cap_key(tenant, subject));
    if project.id != tenant
        || project.owner_subject_id != owner
        || member.role != Role::Member
        || member.status != Status::Active
        || auth.memberships.get(&member.id) != Some(member)
        || local.id != member.id
        || local.subject_id != subject
        || local.project_id != tenant
        || local.role != member.role
        || local.status != PtMemberStatus::Active
        || local.epoch != member.epoch
        || local.version != member.version
        || team
            .members
            .values()
            .any(|m| m.project_id == tenant && m.subject_id == subject && m.id != member.id)
        || grants.next().is_some()
        || base.id != *gid
        || base.version != 1
        || base.delegable
        || base.expires_at.is_some()
        || base.scope.resource_id().is_some()
        || base.issuer_subject_id != owner
        || base.parent_grant_id.as_ref() != Some(&parent.id)
        || parent.id != inv.parent_grant_id
        || parent.parent_grant_id.is_some()
        || parent.expires_at.is_some()
        || !parent.actions.contains(&Action::CapabilityDelegate)
        || base.actions != BTreeSet::from([Action::TicketSelf])
        || current_grant(auth, base, now).is_err()
        || !metadata.is_some_and(|m| m.len() == 1 && m.contains("ticket.self"))
    {
        return Err(denied());
    }
    if inv.id != *id
        || inv.status != PtInvitationStatus::Accepted
        || inv.membership_id.as_ref() != Some(&member.id)
        || inv.accepted_at != Some(local.joined_at)
        || inv.role != member.role
        || inv.scope != base.scope
        || inv.actions != base.actions
        || inv.issuer_epoch != base.issuer_epoch
        || inv.ownership_epoch != base.ownership_epoch
        || inv.audience != audience
        || inv.issuer_subject_id != owner
        || inv.delegable
        || inv.recipient_subject_id != subject
        || inv.project_id != tenant
        || row.id != *id
        || row.project_id != tenant
        || row.state != "ACCEPTED"
        || row.version != 2
        || row.version != inv.version
        || row.accepted_at_secs != inv.accepted_at
        || row.expires_at_secs != inv.expires_at
        || local.joined_at > now
        || row.created_at_secs > local.joined_at
        || local.joined_at >= inv.expires_at
        || row.inviter_subject_id != owner
        || row.recipient_subject_id != subject
        || row.recipient_selector != subject
        || row.role_label != "MEMBER"
        || row.resource_id.is_some()
        || row.resource_version.is_some()
        || row.capabilities != ["ticket.self"]
        || row.revoked_grant_id.is_some()
        || row.revoked_at_secs.is_some()
        || row.support_grant_id.is_some()
        || row.work_base.is_some()
        || row.work_grant_id.is_some()
    {
        return Err(denied());
    }
    let bytes = serde_json::to_vec(&(member, local, inv, row, base, parent, metadata, caps))
        .map_err(|_| denied())?;
    Ok(Some(sha256_domain_hex(b"FT_MEMBER_WORK_V1", &bytes)))
}

#[cfg(all(test, feature = "ft-provisioning", target_os = "linux"))]
#[test]
fn member_work_leaf_preserves_ticket_membership() {
    use crate::{
        core_ops::{ft_connection::tests::exercise_leaf_proof, ft_projects},
        mfa::MfaState,
    };
    let mut state = MfaState::default();
    let tenant = "ft-project-staff";
    let owner = "subj-tg-42";
    let subject = "subj-tg-77";
    let audience = "bot";
    // Mirror the staged workspace only. Activation creates the real owner grant.
    state.authority.projects.insert(
        tenant.into(),
        Project {
            id: tenant.into(),
            owner_subject_id: owner.into(),
            ownership_epoch: 1,
            version: 1,
            status: ProjectStatus::Staged,
        },
    );
    state.ux_home.projects.insert(
        tenant.into(),
        HomeProjectRecord {
            project_id: tenant.into(),
            name: "Staff".into(),
            version: 1,
            state: HomeProjectState::Staged,
            community_id: "community".into(),
            default_locale: "ru".into(),
            resource_setup: None,
        },
    );
    state.ux_home.communities.insert(
        "community".into(),
        CommunityHomeConfig {
            community_id: "community".into(),
            tenant_id: tenant.into(),
            name: "Staff".into(),
            description: String::new(),
            publication_state: PublicationState::Unconfigured,
            default_locale: "ru".into(),
            rules: None,
            primary_resource_id: None,
        },
    );
    state.ft_projects = serde_json::from_value(json!({
        "owners":{(owner):{"version":1,"selected":tenant,
            "progress":{(tenant):{"ownership_epoch":1,"step":"project"}}}},
        "personal":{(tenant):{"owner":owner,"session":"parent","audience":audience,"created_at":10}}
    }))
    .unwrap();
    ft_projects::activate_personal(&mut state, owner, tenant, 1, 11).unwrap();

    let actor = ActorContext {
        subject_id: owner,
        session_id: "parent",
        purpose: "STANDARD",
        now_secs: 12,
        session_expires_at_secs: 500,
        correlation_id: "issue",
    };
    let binding = StepUpActorBinding {
        subject_id: owner.into(),
        session_id: "child".into(),
        audience: audience.into(),
        scope: StepUpIntentScope::Tenant {
            tenant_id: tenant.into(),
        },
        epochs: StepUpEpochBinding {
            identity: "1".parse().unwrap(),
            session: "1".parse().unwrap(),
            membership: Some("1".parse().unwrap()),
            binding: None,
        },
    };
    let scope = json!({"kind":"TENANT","tenant_id":tenant});
    // exercise_leaf_proof generates a fresh device key per call. Each proof uses
    // its own device fixture, while invitations and authority share one state.
    let issue = |s: &mut MfaState, key: &str, caps: &[&str]| -> Result<String, ManagementError> {
        let req = json!({"request_id":key,"idempotency_key":key,"expected_version":1,"scope":scope,
            "input":{"role_label":"MEMBER","recipient_selector":subject,"capabilities":caps}});
        let intent = ft_invite_binding_inner(
            &s.authority,
            binding.clone(),
            tenant,
            &req,
            12,
            Some((&s.project_team, &s.management_ops)),
        )?;
        let mut changed = req.clone();
        changed["request_id"] = json!("different");
        let drift = ft_invite_binding_inner(
            &s.authority,
            binding.clone(),
            tenant,
            &changed,
            12,
            Some((&s.project_team, &s.management_ops)),
        )?;
        let result = invite(
            &s.authority,
            &mut s.project_team,
            &mut s.management_ops,
            &actor,
            &req,
            Some(audience),
            |_, _, _| {
                exercise_leaf_proof(
                    &mut Default::default(),
                    tenant,
                    &intent,
                    &drift,
                    &req,
                    12,
                );
                Ok(())
            },
        )?;
        Ok(result.envelope["result"]["id"].as_str().unwrap().to_owned())
    };
    let accept = |s: &mut MfaState, id: &str| -> Result<String, ManagementError> {
        let recipient = ActorContext {
            subject_id: subject,
            session_id: "recipient",
            ..actor.clone()
        };
        let req = json!({"request_id":"accept","idempotency_key":id,"expected_version":1,
            "scope":scope,"input":{"invitation_id":id}});
        let r = handle_capability_accept(
            &mut s.authority,
            &mut s.project_team,
            &mut s.management_ops,
            &recipient,
            &req,
        )?;
        Ok(r.envelope["result"]["id"].as_str().unwrap().into())
    };
    let source = issue(&mut state, "ticket", &["ticket.self"]).unwrap();
    let base = accept(&mut state, &source).unwrap();
    let original = state.authority.membership(tenant, subject).unwrap().clone();
    let local = state.project_team.members[&original.id].clone();
    assert!(issue(&mut state, "other", &["ticket.read"]).is_err());
    let work = issue(&mut state, "work", &["team.read", "project.read"]).unwrap();
    let mut stale = state.clone();
    stale.authority.grants.get_mut(&base).unwrap().version += 1;
    assert!(accept(&mut stale, &work).is_err());
    let mut stale = state.clone();
    stale
        .management_ops
        .invitations
        .get_mut(&source)
        .unwrap()
        .revoked_grant_id = Some(base.clone());
    assert!(accept(&mut stale, &work).is_err());
    let mut stale = state.clone();
    stale
        .authority
        .memberships
        .get_mut(&original.id)
        .unwrap()
        .epoch += 1;
    assert!(accept(&mut stale, &work).is_err());
    let leaf = accept(&mut state, &work).unwrap();
    let mut state: MfaState = serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
    assert!(issue(&mut state, "second", &["project.read"]).is_err());
    let query = json!({"request_id":"list","scope":scope,"input":{}});
    let list = handle_team_list(&state.authority, &state.management_ops, &actor, &query).unwrap();
    let rows = list.envelope["result"]["members"].as_array().unwrap();
    let row = rows.iter().find(|m| m["subject_id"] == subject).unwrap();
    assert_eq!(row["grants"][0]["grant_id"], base);
    assert!(row["grants"][0].get("work_access").is_none());
    assert_eq!(row["grants"][1]["work_access"], true);
    let revoke = |id: &str| {
        json!({"request_id":"revoke","idempotency_key":"remove","expected_version":1,
        "scope":scope,"input":{"target_kind":"CAPABILITY","capability_grant_id":id,"reason":"Remove work"}})
    };
    assert!(ft_leaf_binding(&state, binding.clone(), tenant, &revoke(&base), 12).is_err());
    let intent = ft_leaf_binding(&state, binding.clone(), tenant, &revoke(&leaf), 12).unwrap();
    let mut changed = revoke(&leaf);
    changed["input"]["reason"] = json!("Different reason");
    let drift = ft_leaf_binding(&state, binding.clone(), tenant, &changed, 12).unwrap();
    exercise_leaf_proof(
        &mut Default::default(),
        tenant,
        &intent,
        &drift,
        &revoke(&leaf),
        12,
    );
    revoke_personal_leaf(&mut state, tenant, &leaf).unwrap();
    assert_eq!(state.authority.memberships[&original.id], original);
    assert_eq!(state.project_team.members[&original.id], local);
    assert_eq!(state.authority.grants[&leaf].status, Status::Revoked);
    assert!(current_grant(&state.authority, &state.authority.grants[&base], 12).is_ok());
    assert_eq!(
        effective_subject_capabilities(
            &state.authority,
            &state.management_ops,
            subject,
            tenant,
            None,
            12
        ),
        BTreeSet::from(["ticket.self".into()])
    );
    let next = issue(&mut state, "replacement", &["team.read"]).unwrap();
    let replacement = accept(&mut state, &next).unwrap();
    assert_eq!(
        state.authority.grants[&replacement].actions,
        BTreeSet::from([Action::TeamRead])
    );
}
