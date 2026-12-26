use super::*;
use crate::{
    core_ops::{
        ft_connection::tests::exercise_leaf_proof, ft_projects,
        portal::support::staff::verify_staff,
    },
    mfa::MfaState,
};

#[test]
fn ft2012_staff_invite_access_follows_accepted_leaf() {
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
    let request = json!({"request_id":"invite","idempotency_key":"issue","expected_version":1,
        "scope":scope,"input":{"role_label":"MODERATOR","recipient_selector":subject,
        "capabilities":["ticket.read","ticket.review","ticket.reply"]}});
    let intent =
        ft_invite_binding(&state.authority, binding.clone(), tenant, &request, 12).unwrap();
    let mut changed = request.clone();
    changed["input"]["capabilities"] = json!(["ticket.read"]);
    let drift = ft_invite_binding(&state.authority, binding, tenant, &changed, 12).unwrap();
    let issued = invite(
        &state.authority,
        &mut state.project_team,
        &mut state.management_ops,
        &actor,
        &request,
        Some(audience),
        |_, _, project| {
            exercise_leaf_proof(
                &mut state.ft_projects.connection,
                project,
                &intent,
                &drift,
                &request,
                12,
            );
            Ok(())
        },
    )
    .unwrap();
    assert!(!verify_staff(&state, subject, tenant, audience, 12));

    let recipient = ActorContext {
        subject_id: subject,
        session_id: "recipient",
        now_secs: 13,
        correlation_id: "accept",
        ..actor
    };
    let accepted = handle_capability_accept(
        &mut state.authority,
        &mut state.project_team,
        &mut state.management_ops,
        &recipient,
        &json!({
            "request_id":"accept","idempotency_key":"accept","expected_version":1,
            "scope":scope,"input":{"invitation_id":issued.envelope["result"]["id"]}
        }),
    )
    .unwrap();
    let id = accepted.envelope["result"]["id"].as_str().unwrap();
    assert_eq!(
        state.authority.grants[id].actions,
        [
            Action::TicketRead,
            Action::TicketReview,
            Action::TicketReply
        ]
        .into_iter()
        .collect()
    );
    assert!(verify_staff(&state, subject, tenant, audience, 13));
    use crate::core_ops::portal::{model::PortalCapability, support::staff::{attach_queue, can_delegate}};
    let source = issued.envelope["result"]["id"].as_str().unwrap();
    assert!(can_delegate(&state, tenant, owner, 13));
    state.portal.revoke_capability(tenant, owner, PortalCapability::PortalSupportTeam);
    assert!(!can_delegate(&state, tenant, owner, 13));
    assert!(attach_queue(&mut state, tenant, subject, audience, source, id, 13).is_err());
    state.portal.grant_capabilities(tenant, owner, &[PortalCapability::PortalSupportTeam]);
    attach_queue(&mut state, tenant, subject, audience, source, id, 13).unwrap();
    assert!(!can_delegate(&state, tenant, subject, 13));
    assert!(state.portal.has_capability(tenant, subject, PortalCapability::PortalSupportTeam));
    assert!(!state.portal.has_capability(tenant, subject, PortalCapability::PortalSupportAppeal));
    revoke_personal_leaf(&mut state, tenant, id).unwrap();
    assert!(!state.portal.has_capability(tenant, subject, PortalCapability::PortalSupportTeam));
    assert!(!state.portal.has_capability(tenant, subject, PortalCapability::PortalSupportRead));
    assert!(!verify_staff(&state, subject, tenant, audience, 14));
}
