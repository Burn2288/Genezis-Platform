//! Personal operator self-service. Only the browser resolves the current
//! project session from its parent cookie, under the same aggregate lock.
use super::*;
use crate::{
    core_ops::ft_projects,
    identity::{
        session::{SessionPurpose, SessionScopeKind},
        store::{DbUtc, IdentityUnitOfWork},
    },
    mfa::{MfaState, shared::VerifiedActor},
};

const SELF: [PortalCapability; 2] = [
    PortalCapability::PortalProfileSelf,
    PortalCapability::PortalHandleSelf,
];
const PROJECTION: &str = "CR-19.portal.projection.v1";

fn denied() -> PortalError {
    PortalError::forbidden("PERSONAL_SELF_REQUIRED")
}

fn verify(
    state: &MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    tenant: &str,
    subject: &str,
) -> Result<(), PortalError> {
    if !actor.matches_uow(uow)
        || !uow.matches_binding(clock.binding())
        || actor.purpose() != SessionPurpose::Standard
        || actor.scope_kind() != SessionScopeKind::Tenant
        || actor.ensure_current(clock.value()).is_err()
        || actor.tenant_id() != Some(tenant)
        || actor.subject_id() != subject
        || !ft_projects::is_personal_project(state, tenant)
    {
        return Err(denied());
    }
    let now = clock.value().timestamp();
    ft_projects::verify_personal(state, subject, tenant, actor.audience(), now)
        .map_err(|_| denied())?;
    authz::ensure_tenant_visible(&state.authority, &state.portal, tenant, subject, now)
}

// The home projection only consults capabilities and OP eligibility. Preserve
// existing actions and keep this additional view out of the persisted state.
pub(crate) fn home(
    state: &MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    req: &Value,
    subject: &str,
) -> Option<PortalState> {
    let tenant = req.pointer("/scope/tenant_id")?.as_str()?;
    verify(state, actor, uow, clock, tenant, subject).ok()?;
    if req.pointer("/input/community_id")?.as_str()?
        != state.ux_home.projects.get(tenant)?.community_id
    {
        return None;
    }
    Some(home_view(&state.portal, tenant, subject))
}

fn home_view(portal: &PortalState, tenant: &str, subject: &str) -> PortalState {
    let mut view = PortalState::default();
    let key = PortalState::cap_key(tenant, subject);
    if let Some(existing) = portal.capabilities.get(&key) {
        view.capabilities.insert(key, existing.clone());
    }
    if portal.is_op_actor(subject) {
        view.op_actors.insert(subject.to_owned());
    }
    view.grant_capabilities(tenant, subject, &SELF);
    view
}

pub(crate) fn dispatch(
    command: &str,
    state: &mut MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    req: &Value,
    parent: &PortalContext<'_>,
) -> Result<PortalOutcome, PortalError> {
    let tenant = actor.tenant_id().ok_or_else(denied)?;
    use super::profile_handle::deletion;
    if command == "CR-16.handle.release.v1" || deletion::handles(command) { return Err(denied()); }
    verify(state, actor, uow, clock, tenant, parent.subject_id)?;
    let ctx = PortalContext {
        subject_id: actor.subject_id(),
        session_id: actor.session_id(),
        session_purpose: "STANDARD",
        session_expires_at_secs: actor.not_after().timestamp(),
        audience_bot_id: actor.audience(),
        now_secs: clock.value().timestamp(),
        ..parent.clone()
    };
    // The owner command is authorized separately in the browser. A configured
    // but unhealthy journal must not silently enable the legacy mutation.
    let journal = if deletion::configured() {
        Some(deletion::projection_guard(state)?)
    } else { None };
    let mut outcome = run(command, state, tenant, &ctx, req)?;
    if command == PROJECTION && journal.is_some() {
        let result = &mut outcome.envelope["result"];
        result["profile_deletion_journal"] = json!(true);
        if let Some(row) = state.portal.profiles.get(actor.subject_id()).filter(|p|
            p.deleted && p.tenant_id == tenant && p.subject_id == actor.subject_id()) {
            result["profile_deletion_operation_id"] = json!(deletion::operation(
                state, actor.subject_id(), &row.profile_id,
            ));
        }
    }
    if command == PROJECTION {
        use super::profile_handle::exports::{self, VisibilityFailure};
        match exports::visible(state, actor, uow, clock) {
            Ok(()) => {
                if let Some(actions) = outcome.envelope["result"]["permitted_actions"].as_array_mut() {
                    actions.push(json!("data.export"));
                    if let Some(selector) = exports::recent(
                        state, tenant, actor.subject_id(), clock.value().timestamp(),
                    ) {
                        outcome.envelope["result"]["recent_own_export"] = selector;
                    }
                }
            }
            Err(stage) if journal.is_some() => {
                use std::io::Write;
                let code = match stage {
                    VisibilityFailure::Current => "FT_EXPORT_VISIBLE_CURRENT",
                    VisibilityFailure::Storage => "FT_EXPORT_VISIBLE_STORAGE",
                    VisibilityFailure::Authority(reason) => {
                        let _ = writeln!(std::io::stderr(), "FT_EXPORT_VISIBLE_AUTHORITY_{}", reason.code());
                        return Ok(outcome);
                    }
                };
                let _ = writeln!(std::io::stderr(), "{code}");
            }
            Err(_) => {}
        }
    }
    Ok(outcome)
}

fn run(
    command: &str,
    state: &mut MfaState,
    tenant: &str,
    ctx: &PortalContext<'_>,
    req: &Value,
) -> Result<PortalOutcome, PortalError> {
    if req["scope"] != json!({"kind":"TENANT","tenant_id":tenant})
        || req.get("security_references").is_some()
    {
        return Err(denied());
    }
    let subject = ctx.subject_id;
    let profile = state.portal.profiles.get(subject);
    let local = profile.filter(|p| p.subject_id == subject && p.tenant_id == tenant);
    match command {
        PROJECTION => {
            let id = req["request_id"]
                .as_str()
                .filter(|s| is_valid_opaque_id(s))
                .ok_or_else(denied)?;
            let mut expected = json!({"request_id":id,"scope":req["scope"]});
            if req.get("input").is_some() {
                expected["input"] = json!({});
            }
            if *req != expected {
                return Err(denied());
            }
            let handles: Vec<_> = state
                .portal
                .handles
                .values()
                .filter(|h| {
                    h.tenant_id.as_deref() == Some(tenant)
                        && h.owner_subject_id.as_deref() == Some(subject)
                        && h.state == HandleState::Claimed
                })
                .map(|h| handle_record_to_wire(h, true))
                .collect();
            let mut view = json!({
                "tenant_id":tenant,"subject_id":subject,"uid_active":true,
                "own_profile":local.filter(|p|!p.deleted).map(profile_to_wire),
                "handle_records":handles,"state_version":state.portal.version.max(1),
                "permitted_actions":SELF.map(|c|c.as_str())
            });
            let read = PortalCapability::PortalPlanRead;
            // Older personal projects can lack a portal row. An explicit
            // revocation retains the row, even when it becomes empty.
            let owner_snapshot = !state.portal.capabilities.contains_key(&PortalState::cap_key(tenant, subject))
                && ctx.session_purpose == "STANDARD"
                && ft_projects::verify_personal(state, subject, tenant, ctx.audience_bot_id, ctx.now_secs).is_ok();
            if owner_snapshot || authz::require_session_portal_capability(
                &state.authority, &state.portal, ctx, tenant, read,
            ).is_ok() {
                view["permitted_actions"] = json!([SELF[0].as_str(), SELF[1].as_str(), read.as_str()]);
                view["entitlements"] = plans::ft::snapshot(state, tenant, ctx.now_secs)?;
            }
            return Ok(PortalOutcome::read_only(wrap_ok(id, view, ctx.correlation_id)));
        }
        "CR-15.profile.create.v1"
        | "CR-15.profile.read.v1"
        | "CR-15.profile.update.v1"
        | "CR-15.profile.publish.v1"
        | "CR-15.profile.unpublish.v1"
        | "CR-15.profile.delete.v1" => {
            if command == "CR-15.profile.create.v1" && state.privacy.global_profiles.values().any(|p|
                p.owner_subject_id == subject && p.state == crate::privacy::model::GlobalProfileState::DeletionPending
            ) {
                return Err(PortalError::invalid_state("PROFILE_DELETION_PENDING"));
            }
            if profile.is_some() && local.is_none() {
                return Err(denied());
            }
        }
        "CR-16.handle.availability.v1" | "CR-16.handle.claim.v1" => {}
        "CR-16.handle.release.v1" => {
            let key = model::normalize_global_handle(
                req["input"]["handle"].as_str().ok_or_else(denied)?,
            )?;
            // The handler checks ownership after idempotency (release clears owner).
            if state.portal.handles.get(&key).is_none_or(|h| {
                h.tenant_id.as_deref() != Some(tenant) || h.normalized_handle != key
            }) {
                return Err(denied());
            }
        }
        _ => return Err(denied()),
    }
    // No await or early return between installing and restoring the exact
    // capability entry. The browser only writes the aggregate after return.
    let key = PortalState::cap_key(tenant, subject);
    let previous = state
        .portal
        .capabilities
        .insert(key.clone(), SELF.into_iter().collect());
    let result = dispatch_portal_contract(command, state, ctx, req);
    if let Some(caps) = previous {
        state.portal.capabilities.insert(key, caps);
    } else {
        state.portal.capabilities.remove(&key);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    const TENANT: &str = "ft-project-test";
    const OWNER: &str = "owner";
    fn ctx() -> PortalContext<'static> {
        PortalContext {
            subject_id: OWNER,
            session_id: "session",
            session_purpose: "STANDARD",
            session_expires_at_secs: 200,
            audience_bot_id: "bot",
            locale: "ru",
            correlation_id: "corr",
            now_secs: 100,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }
    fn request(input: Value) -> Value {
        json!({"request_id":"request","scope":{"kind":"TENANT","tenant_id":TENANT},"input":input})
    }
    fn call(s: &mut MfaState, cmd: &str, input: Value, version: u64) -> Result<Value, PortalError> {
        let before = s.portal.capabilities.clone();
        let mut r = request(input);
        if version > 0 {
            r["idempotency_key"] = json!(format!("key-{version}"));
            r["expected_version"] = json!(version);
        }
        let out = run(cmd, s, TENANT, &ctx(), &r);
        assert_eq!(s.portal.capabilities, before);
        out.map(|o| o.envelope["result"].clone())
    }
    #[test]
    fn ft_profile_and_growth_share_platform_caps() {
        use crate::authority::model::{Resource, ResourceStatus};
        use plans::ft::{check_growth, Growth};
        let mut s = MfaState::default();
        let now = ctx().now_secs;
        s.portal.grant_capabilities(TENANT, OWNER, &[PortalCapability::PortalPlanRead]);
        s.platform_settings.defaults.max_rules = Some(1);
        s.platform_settings.defaults.max_resources = Some(1);
        for (id, live) in [("active", Some(1)), ("draft", None)] {
            let rule = s.rule_editor.rules.entry(id.into()).or_default();
            rule.tenant_id = TENANT.into();
            rule.rule_id = id.into();
            rule.published_version = live;
        }
        s.authority.resources.insert("r".into(), Resource {
            id: "r".into(), project_id: TENANT.into(), version: 1, status: ResourceStatus::Staged,
        });
        let before = s.portal.clone();
        let view = call(&mut s, PROJECTION, json!({}), 0).unwrap();
        let plan = &view["entitlements"];
        for key in ["max_rules", "max_resources"] {
            assert_eq!(plan["limits"][key], 1);
        }
        assert_eq!(plan["rules_used"], 1);
        assert_eq!(plan["resources_used"], 1);
        for op in [Growth::Publish("draft"), Growth::RegisterResource] {
            assert_eq!(check_growth(&s, TENANT, now, op).unwrap_err().code, "QUOTA_EXCEEDED");
        }
        check_growth(&s, TENANT, now, Growth::Publish("active")).unwrap();
        s.platform_settings.defaults.max_resources = Some(100);
        s.platform_settings.defaults.rules_enabled = false;
        let plan = plans::ft::snapshot(&s, TENANT, now).unwrap();
        assert_eq!(plan["limits"]["max_resources"], model::PlanTier::Free.limits().max_resources);
        assert_eq!(plan["limits"]["max_rules"], 0);
        check_growth(&s, TENANT, now, Growth::RegisterResource).unwrap();
        assert!(check_growth(&s, TENANT, now, Growth::Publish("active")).is_err());
        assert_eq!(s.portal, before);
    }

    #[test]
    fn activated_owner_plan_projection() {
        use crate::authority::model::{Project, ProjectStatus};
        use crate::core_ops::home_projection::{
            CommunityHomeConfig, HomeProjectRecord, HomeProjectState, PublicationState,
        };
        let state = &mut MfaState::default();
        let id = "ft-project-0123456789abcdef0123456789abcdef".to_owned();
        let community = "ft-community-42".to_owned();
        let owner = "subj-tg-42";
        let name = "Test";
        let description = "";
        let locale = state.platform_settings.presentation.default_locale.clone();
        state.authority.version += 1;
        state.authority.projects.insert(
            id.clone(),
            Project {
                id: id.clone(),
                owner_subject_id: owner.into(),
                ownership_epoch: 1,
                version: 1,
                status: ProjectStatus::Staged,
            },
        );
        state.ux_home.projects.insert(
            id.clone(),
            HomeProjectRecord {
                project_id: id.clone(),
                name: name.into(),
                version: 1,
                state: HomeProjectState::Staged,
                community_id: community.clone(),
                default_locale: locale.clone(),
                resource_setup: None,
            },
        );
        state.ux_home.communities.insert(
            community.clone(),
            CommunityHomeConfig {
                community_id: community,
                tenant_id: id.clone(),
                name: name.into(),
                description: description.into(),
                publication_state: PublicationState::Unconfigured,
                default_locale: locale,
                rules: None,
                primary_resource_id: None,
            },
        );
        state.ft_projects = serde_json::from_value(json!({
            "owners": {(owner): {"version":1,"selected":id,"progress":{
                (id.clone()): {"ownership_epoch":1,"step":"project"}
            }}},
            "personal": {(id.clone()): {"owner":owner,"session":"session","audience":"bot","created_at":10}}
        })).unwrap();
        ft_projects::activate_personal(state, owner, &id, 1, 20).unwrap();
        let context = PortalContext { subject_id: owner, ..ctx() };
        let req = json!({"request_id":"req-portal-proj-42","scope":{"kind":"TENANT","tenant_id":id},"input":{}});
        let project = |s: &mut MfaState| {
            ft_projects::verify_personal(s, owner, &id, "bot", 100).unwrap();
            run(PROJECTION, s, &id, &context, &req).unwrap().envelope["result"].clone()
        };
        let view = project(state);
        assert_eq!(view["entitlements"]["tenant_id"], id);
        assert_eq!(view["entitlements"]["plan_tier"], "FREE");
        assert!(view["permitted_actions"].as_array().unwrap().contains(&json!("portal.plan.read")));
        assert!(run(PROJECTION, state, TENANT, &context, &req).is_err());

        let key = PortalState::cap_key(&id, owner);
        let saved = state.portal.capabilities.remove(&key).unwrap();
        let legacy = project(state);
        assert_eq!(legacy["entitlements"], view["entitlements"]);
        assert_eq!(legacy["permitted_actions"], view["permitted_actions"]);
        assert!(!state.portal.capabilities.contains_key(&key));
        let other = PortalContext { subject_id: "subj-tg-99", ..ctx() };
        let foreign = run(PROJECTION, state, &id, &other, &req).unwrap();
        assert!(foreign.envelope["result"].get("entitlements").is_none());
        state.portal.capabilities.insert(key, saved);

        let read = PortalCapability::PortalPlanRead;
        state.portal.grant_capabilities(TENANT, owner, &[read]);
        state.portal.revoke_capability(&id, owner, read);
        ft_projects::activate_personal(state, owner, &id, 2, 90).unwrap();
        let denied = project(state);
        assert!(denied.get("entitlements").is_none());
        assert!(!denied["permitted_actions"].as_array().unwrap().contains(&json!("portal.plan.read")));
    }

    #[test]
    fn personal_plan_visible_only_with_current_read_grant() {
        let s = &mut MfaState::default();
        let read = PortalCapability::PortalPlanRead;
        s.portal.grant_capabilities(TENANT, OWNER, &[read]);
        let view = call(s, PROJECTION, json!({}), 0).unwrap();
        assert_eq!(view["entitlements"]["tenant_id"], TENANT);
        assert_eq!(view["entitlements"]["plan_tier"], "FREE");
        assert_eq!(view["entitlements"]["billing_payments_enabled"], false);
        assert!(view["permitted_actions"].as_array().unwrap().contains(&json!(read.as_str())));
        s.portal.revoke_capability(TENANT, OWNER, read);
        assert!(call(s, PROJECTION, json!({}), 0).unwrap().get("entitlements").is_none());
    }

    #[test]
    fn self_lifecycle_keeps_contract_checks_and_restores_grants() {
        let s = &mut MfaState::default();
        let create = "CR-15.profile.create.v1";
        let read = "CR-15.profile.read.v1";
        assert!(call(s, create, json!({"notice_version":"v1","opt_in":false}), 1).is_err());
        call(s, create, json!({"notice_version":"v1","opt_in":true}), 1).unwrap();
        assert_eq!(
            call(s, read, json!({}), 0).unwrap()["own_profile"]["visibility"],
            "PRIVATE"
        );
        assert!(dispatch_portal_contract(read, s, &ctx(), &request(json!({}))).is_err());
        s.portal
            .grant_capabilities(TENANT, OWNER, &[PortalCapability::PortalRead]);
        let update = "CR-15.profile.update.v1";
        assert!(call(s, update, json!({"display_name":"Alice"}), 9).is_err());
        call(s, update, json!({"display_name":"Alice"}), 1).unwrap();
        call(
            s,
            "CR-15.profile.publish.v1",
            json!({"visibility":"COMMUNITY","published_fields":["display_name"]}),
            2,
        )
        .unwrap();
        call(s, "CR-15.profile.unpublish.v1", json!({}), 3).unwrap();
        call(
            s,
            "CR-15.profile.delete.v1",
            json!({"reason_code":"USER_REQUEST","confirmation_ref":"confirm"}),
            4,
        )
        .unwrap();
        assert!(call(s, read, json!({}), 0).unwrap()["own_profile"].is_null());
    }
    #[test]
    fn own_projection_and_handle_fences() {
        let s = &mut MfaState::default();
        let release = "CR-16.handle.release.v1";
        let handle = json!({"handle":"@Alice"});
        let input = json!({"handle":"@Alice","generation":1});
        call(s, "CR-16.handle.availability.v1", handle.clone(), 0).unwrap();
        call(s, "CR-16.handle.claim.v1", handle, 1).unwrap();
        let view = call(s, PROJECTION, json!({}), 0).unwrap();
        assert_eq!(
            view["permitted_actions"],
            json!(["portal.profile.self", "portal.handle.self"])
        );
        assert_eq!(view["handle_records"].as_array().unwrap().len(), 1);
        assert!(view.get("audit_log").is_none() && view.get("tickets").is_none());
        for (owner, tenant) in [(OWNER, "other"), ("other", TENANT)] {
            let h = s.portal.handles.get_mut("alice").unwrap();
            h.tenant_id = Some(tenant.into());
            h.owner_subject_id = Some(owner.into());
            assert_eq!(
                call(s, PROJECTION, json!({}), 0).unwrap()["handle_records"],
                json!([])
            );
            assert!(call(s, release, input.clone(), 1).is_err());
        }
        s.portal.handles.get_mut("alice").unwrap().owner_subject_id = Some(OWNER.into());
        call(s, release, input.clone(), 1).unwrap();
        call(s, release, input, 1).unwrap();
        assert_eq!(s.portal.handles["alice"].state, HandleState::Quarantined);
    }
    #[test]
    fn reject_foreign_profile_and_privileged_or_ambiguous_requests() {
        let s = &mut MfaState::default();
        call(
            s,
            "CR-15.profile.create.v1",
            json!({"notice_version":"v1","opt_in":true}),
            1,
        )
        .unwrap();
        s.portal.profiles.get_mut(OWNER).unwrap().tenant_id = "other".into();
        let before = s.portal.clone();
        assert!(call(s, PROJECTION, json!({}), 0).unwrap()["own_profile"].is_null());
        for cmd in [
            "CR-15.profile.read.v1",
            "CR-15.profile.lookup.v1",
            "CR-16.handle.reissue.review.v1",
            "CR-14.op.case.open.v1",
        ] {
            assert_eq!(call(s, cmd, json!({}), 0).unwrap_err().status, 403);
        }
        for field in [
            "community_id",
            "target_subject_id",
            "handle_query",
            "now_secs",
        ] {
            assert!(call(s, PROJECTION, json!({(field):"other"}), 0).is_err());
        }
        let mut req = request(json!({}));
        req["scope"]["tenant_id"] = json!("other");
        assert!(run(PROJECTION, s, TENANT, &ctx(), &req).is_err());
        assert_eq!(s.portal, before);
    }

    #[test]
    fn home_adds_only_the_two_self_actions_to_the_verified_pair() {
        use crate::core_ops::{browser_session, home_projection};
        let mut s = MfaState::default();
        browser_session::ensure_synthetic_dev25_fixtures(&mut s);
        let tenant = "proj-alpha";
        let subject = "subj-dev25-owner";
        s.portal = PortalState::default();
        s.portal
            .grant_capabilities(tenant, subject, &[PortalCapability::PortalSupportSelf]);
        let view = home_view(&s.portal, tenant, subject);
        let actions = |portal: &PortalState| {
            let out = home_projection::handle_home_read_with_all_domains_and_portal(
                &s.ux_home,
                &s.onboarding,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(portal),
                &s.authority,
                Some(subject),
                Some("ru"),
                &json!({
                    "request_id":"home","scope":{"kind":"TENANT","tenant_id":tenant},
                    "input":{"community_id":"comm-alpha"}
                }),
                model::DEV36_SEED_TS_SECS,
            )
            .unwrap();
            out["result"]["permitted_actions"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|a| a["command_id"].as_str())
                .filter(|a| a.starts_with("portal."))
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        assert_eq!(actions(&s.portal), ["portal.support.self"]);
        assert_eq!(
            actions(&view),
            [
                "portal.handle.self",
                "portal.profile.self",
                "portal.support.self"
            ]
        );
        for cap in SELF {
            assert!(!view.has_capability("other", subject, cap));
            assert!(!view.has_capability(tenant, "other", cap));
        }
    }
}
