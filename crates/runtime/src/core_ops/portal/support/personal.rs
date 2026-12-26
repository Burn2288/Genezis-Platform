//! Separate author and explicitly authorized project queue routes. The browser must resolve ft_scoped_actor
//! from the current parent cookie in this same locked UOW before dispatch.
use super::*;
use crate::{
    authority::{
        model::{Action, Scope},
        policy,
    },
    core_ops::ft_projects,
    identity::{
        session::{SessionPurpose, SessionScopeKind},
        store::{DbUtc, IdentityUnitOfWork},
    },
    mfa::{MfaState, shared::VerifiedActor},
};

const AVAILABILITY: &str = "CR-11.ticket.get_availability.v1";
const PROJECTION: &str = "CR-19.portal.projection.v1";

#[derive(Clone, Copy)]
pub(super) struct Author<'a> {
    tenant: &'a str,
    community_id: &'a str,
    can_read_hours: bool,
}

impl Author<'_> {
    // The verified home binds this FT project to its community even before
    // it sets hours. Another project's schedule cannot establish that binding.
    fn queue_community(self, portal: &PortalState, tenant: &str, community: &str) -> Result<(), PortalError> {
        self.community(tenant, community)?;
        if portal.support_hours.get(community).is_some_and(|hours|
            hours.tenant_id != tenant || hours.community_id != community
        ) {
            return Err(PortalError::not_found("COMMUNITY_NOT_FOUND"));
        }
        Ok(())
    }

    pub(super) fn community(self, tenant: &str, community: &str) -> Result<(), PortalError> {
        if tenant != self.tenant || community != self.community_id || !is_valid_opaque_id(community)
        {
            return Err(PortalError::not_found("COMMUNITY_NOT_FOUND"));
        }
        Ok(())
    }

    fn require_ticket(
        self,
        portal: &PortalState,
        subject: &str,
        id: &str,
    ) -> Result<(), PortalError> {
        let missing = || PortalError::not_found("TICKET_NOT_FOUND");
        let t = portal.tickets.get(id).ok_or_else(missing)?;
        if t.ticket_id != id
            || t.author_subject_id != subject
            || t.tenant_id != self.tenant
            || t.community_id != self.community_id
        {
            return Err(missing());
        }
        Ok(())
    }

    fn dispatch(
        self,
        command: &str,
        portal: &mut PortalState,
        ctx: &PortalContext<'_>,
        req: &Value,
    ) -> Result<PortalOutcome, PortalError> {
        let denied = || PortalError::forbidden("PERSONAL_SUPPORT_REQUIRED");
        if ctx.session_purpose != "STANDARD"
            || ctx.session_expires_at_secs <= ctx.now_secs
            || !is_valid_opaque_id(ctx.session_id)
            || !is_valid_opaque_id(ctx.subject_id)
            || req.pointer("/scope/kind").and_then(Value::as_str) != Some("TENANT")
            || req.pointer("/scope/tenant_id").and_then(Value::as_str) != Some(self.tenant)
            || req.pointer("/scope/resource_id").is_some()
            || req.get("security_references").is_some()
        {
            return Err(denied());
        }
        let access = TicketAccess::Personal(self);
        if matches!(command, PROJECTION | AVAILABILITY) {
            let id = req["request_id"].as_str().filter(|s| is_valid_opaque_id(s)).ok_or_else(denied)?;
            if *req != json!({"request_id": id, "scope": {"kind":"TENANT","tenant_id":self.tenant},
                "input":{"community_id":self.community_id}}) {
                return Err(denied());
            }
            if command == AVAILABILITY {
                if !self.can_read_hours {
                    return Err(PortalError::forbidden("CAPABILITY_REQUIRED"));
                }
                // The exact envelope above binds the request to the verified home.
                if !is_valid_opaque_id(self.community_id) {
                    return Err(denied());
                }
                let hours = portal.support_hours.get(self.community_id)
                    .filter(|h| h.tenant_id == self.tenant && h.community_id == self.community_id)
                    .ok_or_else(|| PortalError::not_found("COMMUNITY_NOT_FOUND"))?;
                return Ok(PortalOutcome::read_only(wrap_ok(
                    id, support_hours_to_wire(hours), ctx.correlation_id,
                )));
            }
            let mut list = req.clone();
            list["input"]["view"] = json!("MY");
            let mut out = self.dispatch("CR-11.ticket.list.v1", portal, ctx, &list)?;
            let data = &mut out.envelope["result"];
            data["subject_id"] = json!(ctx.subject_id);
            data["tenant_id"] = json!(self.tenant);
            data["state_version"] = json!(portal.version.max(1));
            // Presentation only. TicketAccess::Personal remains author-only.
            data["permitted_actions"] = if self.can_read_hours {
                json!(["portal.support.self", "portal.support.read"])
            } else {
                json!(["portal.support.self"])
            };
            for key in ["diagnostic_refs", "redacted_diagnostics", "appealable_restrictions", "op_cases", "jit_grants"] {
                data[key] = json!([]);
            }
            return Ok(out);
        }
        let mut out = match command {
            CMD_TICKET_CREATE
                if matches!(req.pointer("/input/kind").and_then(Value::as_str),
                    Some("GENERAL" | "COMPLAINT" | "APPEAL"))
                    && req.pointer("/input/topic_resource_id").is_none() =>
            {
                ticket_create(access, portal, ctx, req)?
            }
            "CR-11.ticket.list.v1" => ticket_list(access, portal, ctx, req)?,
            "CR-11.ticket.read.v1" | CMD_TICKET_REPLY | CMD_TICKET_REOPEN => {
                let missing = || PortalError::not_found("TICKET_NOT_FOUND");
                let id = req
                    .pointer("/input/ticket_id")
                    .and_then(Value::as_str)
                    .ok_or_else(missing)?;
                // Check before even an idempotency hit. Foreign and unknown IDs look alike.
                self.require_ticket(portal, ctx.subject_id, id)?;
                if command == CMD_TICKET_REPLY {
                    ticket_reply(access, portal, ctx, req)?
                } else if command == CMD_TICKET_REOPEN {
                    ticket_reopen(access, portal, ctx, req)?
                } else {
                    ticket_read(access, portal, ctx, req)?
                }
            }
            _ => return Err(denied()),
        };
        // Keep the standard ticket shape without exposing operator references.
        let strip = |ticket: &mut Value| {
            ticket["linked_diagnostics"] = json!([]);
            ticket["assignee_id"] = Value::Null;
            ticket["escalated_queue_id"] = Value::Null;
        };
        if let Some(ticket) = out.envelope.pointer_mut("/result/ticket") {
            // Creation replays carry a cached ticket as well.
            let id = ticket["ticket_id"].as_str().ok_or_else(denied)?;
            self.require_ticket(portal, ctx.subject_id, id)?;
            if ticket["author_subject_id"] != ctx.subject_id
                || ticket["tenant_id"] != self.tenant
                || ticket["community_id"] != self.community_id
            {
                return Err(denied());
            }
            strip(ticket);
        }
        if let Some(Value::Array(tickets)) = out.envelope.pointer_mut("/result/tickets") {
            tickets.iter_mut().for_each(strip);
        }
        Ok(out)
    }
}

/// S1 verifies the admission before calling this in the locked project UOW.
/// An invitation is never a substitute for a current member and TicketSelf.
pub(crate) fn member_action(
    state: &mut MfaState, actor: &VerifiedActor, uow: &IdentityUnitOfWork, clock: &DbUtc,
    community: &str, command: &str, request: &Value,
) -> std::result::Result<Value, ()> {
    use crate::authority::model::Role;

    let tenant = actor.tenant_id().ok_or(())?;
    let subject = actor.subject_id();
    let now = clock.value().timestamp();
    if !uow.matches_binding(clock.binding()) || actor.bootstrap_nomination_id().is_some()
        || state.platform_restrictions.check_entry(subject).is_err()
        || crate::core_ops::spaces::authz::has_blocking_entry_sanction_at(&state.entry, tenant, subject, now)
    {
        return Err(());
    }
    // authorize checks the bound UOW, current STANDARD tenant session, active
    // membership, project status and the entire scoped capability chain.
    let scope = Scope::Project { project_id: tenant.to_owned() };
    let decision = policy::authorize(&state.authority, actor, uow, Action::TicketSelf, &scope, clock.value())
        .map_err(|_| ())?;
    let project = state.authority.projects.get(tenant).ok_or(())?;
    if decision.role != Role::Member || project.owner_subject_id == subject {
        return Err(());
    }
    ft_projects::verify_personal(state, &project.owner_subject_id, tenant, actor.audience(), now)
        .map_err(|_| ())?;
    let home = state.ux_home.projects.get(tenant).ok_or(())?;
    if home.community_id != community || !state.ux_home.communities.get(community)
        .is_some_and(|c| c.community_id == community && c.tenant_id == tenant)
    {
        return Err(());
    }
    // Project membership alone does not establish admission to this community.
    use crate::core_ops::access_queue::model::{AccessRequestKind, AccessRequestState};
    use crate::core_ops::entry::model::{EntryLocalDecision, ObservationPresence};
    let primary = state.ux_home.communities[community].primary_resource_id.as_deref()
        .filter(|id| is_valid_opaque_id(id)).ok_or(())?;
    let admission = state.access_queue.requests.values().filter(|r|
        r.tenant_id == tenant && r.community_id == community && r.subject_id == subject
            && r.resource_id == primary && r.kind == AccessRequestKind::Join
    ).max_by_key(|r| (r.created_at_secs, r.updated_at_secs, r.id.as_str())).ok_or(())?;
    if admission.state != AccessRequestState::Approved || admission.updated_at_secs > now
        || admission.decided_at_secs.is_none_or(|t| t < admission.created_at_secs || t > now)
        || state.entry.latest_episode_for_subject(tenant, primary, subject).is_some_and(|ep|
            ep.community_id != community || ep.local_decision != EntryLocalDecision::Approved
                || ep.telegram_observation == ObservationPresence::Absent
                || admission.episode_id.as_ref().is_some_and(|id| id != &ep.episode_id))
    {
        return Err(());
    }
    let ctx = PortalContext {
        subject_id: subject, session_id: actor.session_id(), session_purpose: "STANDARD",
        session_expires_at_secs: actor.not_after().timestamp(), audience_bot_id: actor.audience(),
        locale: &home.default_locale, correlation_id: request["request_id"].as_str().ok_or(())?,
        now_secs: now, idempotency_key: None, expected_version: None, security_references: None,
    };
    let author = Author { tenant, community_id: community, can_read_hours: false };
    member_ticket(author, &mut state.portal, &ctx, command, request)
}

fn member_ticket(
    author: Author<'_>, portal: &mut PortalState, ctx: &PortalContext<'_>, command: &str, request: &Value,
) -> std::result::Result<Value, ()> {
    let scope = json!({"kind":"TENANT","tenant_id":author.tenant});
    if request.get("scope").is_some_and(|v| v != &scope) || !request["input"].is_object() {
        return Err(());
    }
    let mut req = request.clone();
    req["scope"] = scope;
    let input = &mut req["input"];
    match command {
        CMD_TICKET_CREATE if input["kind"] == "GENERAL" => {}
        "CR-11.ticket.list.v1" if input["view"] == "MY" => {}
        "CR-11.ticket.read.v1" | CMD_TICKET_REOPEN => {}
        CMD_TICKET_REPLY if input["visibility"] == "PUBLIC" => {}
        _ => return Err(()),
    }
    if matches!(command, CMD_TICKET_CREATE | "CR-11.ticket.list.v1") {
        if input.get("community_id").is_some_and(|id| id != author.community_id) {
            return Err(());
        }
        input["community_id"] = json!(author.community_id);
    }
    let mut out = author.dispatch(command, portal, ctx, &req).map_err(|_| ())?;
    let result = out.envelope.get_mut("result").ok_or(())?;
    let public = |ticket: &mut Value| -> std::result::Result<(), ()> {
        let id = ticket["ticket_id"].as_str().ok_or(())?;
        author.require_ticket(portal, ctx.subject_id, id).map_err(|_| ())?;
        let current = portal.tickets.get(id).ok_or(())?;
        // A closed ticket has a public outcome. Never send notes or operator references.
        let closed = current.state == TicketState::Closed && ticket["state"] == "CLOSED"
            && ticket["version"].as_u64() == Some(current.version);
        ticket["messages"].as_array_mut().ok_or(())?.retain(|m| m["visibility"] == "PUBLIC");
        if !closed { ticket["resolution_note"] = Value::Null; }
        ticket["can_reopen"] = json!(closed && recent_closure(portal, current, ctx.now_secs).is_some());
        Ok(())
    };
    if command == "CR-11.ticket.list.v1" {
        for ticket in result["tickets"].as_array_mut().ok_or(())? {
            public(ticket)?;
        }
    } else {
        public(&mut result["ticket"])?;
    }
    Ok(result.take())
}

// CR-11 resolves both operation IDs and ref aliases. Reject ambiguous matches
// before dispatch (including replays), and never copy diagnostic content.
fn diagnostic_choices(
    state: &MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    tenant: &str,
    community: &str,
) -> std::collections::BTreeMap<String, (String, String)> {
    let rows = &state.portal.redacted_diagnostics;
    let mut seen = BTreeSet::new();
    let mut ambiguous = BTreeSet::new();
    for d in rows.values().filter(|d| d.tenant_id == tenant) {
        for id in [d.operation_id.as_str(), d.diagnostic_ref_id.as_str()].into_iter().collect::<BTreeSet<_>>() {
            if !seen.insert(id) {
                ambiguous.insert(id);
            }
        }
    }
    rows.iter().filter_map(|(key, d)| {
        if d.tenant_id != tenant || key != &d.diagnostic_ref_id || !d.tenant_redacted
            || !d.secrets_stripped || d.visibility != "OP_REDACTED"
            || !is_valid_opaque_id(&d.operation_id) || !is_valid_opaque_id(key)
            || ambiguous.contains(d.operation_id.as_str()) {
            return None;
        }
        let meta = state.entry.resource_meta.get(&d.resource_id)?;
        if meta.tenant_id != tenant || meta.resource_id != d.resource_id
            || meta.community_id.as_deref() != Some(community) {
            return None;
        }
        let scope = Scope::Resource { project_id: tenant.into(), resource_id: d.resource_id.clone() };
        policy::authorize(&state.authority, actor, uow, Action::DiagnosticsRead, &scope, clock.value()).ok()?;
        Some((d.operation_id.clone(), (key.clone(), d.resource_id.clone())))
    }).collect()
}

pub(crate) fn dispatch_personal(
    command: &str,
    state: &mut MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    req: &Value,
    corr: &str,
) -> Result<PortalOutcome, PortalError> {
    let denied = || PortalError::forbidden("PERSONAL_SUPPORT_REQUIRED");
    if !actor.matches_uow(uow)
        || !uow.matches_binding(clock.binding())
        || actor.purpose() != SessionPurpose::Standard
        || actor.scope_kind() != SessionScopeKind::Tenant
        || actor.ensure_current(clock.value()).is_err()
    {
        return Err(denied());
    }
    let tenant = actor.tenant_id().ok_or_else(denied)?;
    let now = clock.value().timestamp();
    let staff = ft_projects::verify_personal(state, actor.subject_id(), tenant, actor.audience(), now).is_err();
    if staff && (!super::staff::verify_staff(state, actor.subject_id(), tenant, actor.audience(), now)
        || state.platform_restrictions.check_entry(actor.subject_id()).is_err()) {
        return Err(denied());
    }
    authz::ensure_tenant_visible(
        &state.authority,
        &state.portal,
        tenant,
        actor.subject_id(),
        now,
    )?;
    let home = state.ux_home.projects.get(tenant).ok_or_else(denied)?;
    // verify_personal checks the home project and its community in this UOW.
    let can_read_hours = matches!(command, PROJECTION | AVAILABILITY | schedule::SAVE)
        && policy::authorize(
            &state.authority,
            actor,
            uow,
            Action::SupportAvailability,
            &Scope::Project { project_id: tenant.to_owned() },
            clock.value(),
        ).is_ok();
    if command == CMD_TICKET_REOPEN {
        policy::authorize(&state.authority, actor, uow, Action::TicketReopen,
            &Scope::Project { project_id: tenant.to_owned() }, clock.value())
            .map_err(|_| denied())?;
    }
    let author = Author {
        can_read_hours,
        tenant,
        community_id: &home.community_id,
    };
    let ctx = PortalContext {
        subject_id: actor.subject_id(),
        session_id: actor.session_id(),
        session_purpose: "STANDARD",
        session_expires_at_secs: actor.not_after().timestamp(),
        audience_bot_id: actor.audience(),
        locale: &home.default_locale,
        correlation_id: corr,
        now_secs: now,
        idempotency_key: None,
        expected_version: None,
        security_references: None,
    };
    // Keep MY and its replay namespace author-only. A presentation role or
    // schedule permission never substitutes for the existing CR-11 grants.
    let list_queue = command == "CR-11.ticket.list.v1" && req["input"]["view"] == "QUEUE";
    let target = req["input"]["ticket_id"].as_str()
        .and_then(|id| state.portal.tickets.get(id).filter(|t| t.ticket_id == id
            && t.tenant_id == tenant && t.community_id == home.community_id));
    // Own replies and reopens retain the author-only path and replay namespace.
    let staff_write = match command {
        CMD_TICKET_ASSIGN | CMD_TICKET_ESCALATE | CMD_TICKET_CLOSE | CMD_APPEAL_REVIEW
        | CMD_TICKET_LINK_DIAGNOSTIC => true,
        CMD_TICKET_REPLY | CMD_TICKET_REOPEN =>
            target.is_some_and(|t| t.author_subject_id != ctx.subject_id),
        _ => false,
    };
    let queue_read = command == PROJECTION || list_queue || staff_write;
    if staff && !(list_queue || (staff_write && matches!(command,
        CMD_TICKET_ASSIGN | CMD_TICKET_REPLY | CMD_TICKET_ESCALATE | CMD_TICKET_CLOSE | CMD_TICKET_REOPEN))) {
        return Err(denied());
    }
    let allowed = |action| policy::authorize(&state.authority, actor, uow, action,
        &Scope::Project { project_id: tenant.to_owned() }, clock.value()).is_ok();
    let queue_authorized = queue_read && allowed(Action::TicketRead)
        && queue::Queue::new(&state.authority, &state.portal, tenant, now).can_read(ctx.subject_id);
    let available = queue_authorized
        && author.queue_community(&state.portal, tenant, &home.community_id).is_ok();
    if list_queue || staff_write {
        if !available || req["scope"] != json!({"kind":"TENANT","tenant_id":tenant})
            || req.get("security_references").is_some() {
            return Err(denied());
        }
        let diagnostics = if !staff && (list_queue || command == CMD_TICKET_LINK_DIAGNOSTIC) {
            diagnostic_choices(state, actor, uow, clock, tenant, &home.community_id)
        } else {
            Default::default()
        };
        if list_queue {
            if req["input"]["community_id"] != home.community_id {
                return Err(denied());
            }
            let mut out = ticket_list_in(
                TicketAccess::Portal(&state.authority), &state.portal, &ctx, req,
                |t, c| author.queue_community(&state.portal, t, c),
            )?;
            let result = &mut out.envelope["result"];
            if !allowed(Action::TicketAssign) {
                result["assignees"] = json!([]);
            }
            // The list handler already checks per-ticket eligibility, assignment,
            // appeal review, closure receipt and the seven-day reopen window.
            // Intersect these flags with the current scoped actor's permissions.
            let resolve = allowed(Action::TicketResolve);
            let reply = allowed(Action::TicketReply);
            let flags = [
                ("can_reply", reply),
                ("can_note", reply && resolve),
                ("can_close", resolve && allowed(Action::TicketClose)),
                ("can_reopen", allowed(Action::TicketReopen)),
                ("can_review", allowed(Action::TicketReview) && allowed(Action::AppealReview)),
            ];
            let escalate = allowed(Action::TicketEscalate);
            for ticket in result["tickets"].as_array_mut().ok_or_else(denied)? {
                let staff = ticket["author_subject_id"] != ctx.subject_id;
                let links = ticket["linked_diagnostics"].as_array_mut().ok_or_else(denied)?;
                links.retain(|link| staff && link["operation_id"].as_str()
                    .and_then(|op| diagnostics.get(op))
                    .is_some_and(|(id, _)| link["diagnostic_ref_id"] == id.as_str()));
                if staff && ticket["state"] != "CLOSED" {
                    let choices: Vec<_> = diagnostics.iter().filter_map(|(op, (_, resource))| {
                        if ticket["topic_resource_id"].as_str().is_some_and(|r| r != resource.as_str())
                            || ticket["linked_diagnostics"].as_array()?.iter()
                                .any(|link| link["operation_id"] == op.as_str()) {
                            return None;
                        }
                        Some(op)
                    }).collect();
                    ticket["diagnostic_operations"] = json!(choices);
                }
                for (key, permitted) in flags {
                    if !permitted {
                        ticket[key] = json!(false);
                    }
                }
                if ticket["can_review"] != true {
                    ticket.as_object_mut().ok_or_else(denied)?.remove("review_basis");
                }
                if !escalate {
                    ticket.as_object_mut().ok_or_else(denied)?.remove("escalation_target");
                }
            }
            return Ok(out);
        }
        let current = target.ok_or_else(|| PortalError::not_found("TICKET_NOT_FOUND"))?;
        let id = current.ticket_id.clone();
        // Dispatch through CR-11 so its permission checks also run on replays.
        let mut out = match command {
            CMD_TICKET_LINK_DIAGNOSTIC => {
                let op = req["input"]["operation_id"].as_str().ok_or_else(denied)?;
                let (_, resource) = diagnostics.get(op).ok_or_else(denied)?;
                if current.author_subject_id == ctx.subject_id || current.state == TicketState::Closed
                    || current.topic_resource_id.as_ref().is_some_and(|r| r != resource) {
                    return Err(denied());
                }
                handle_ticket_link_diagnostic(&state.authority, &mut state.portal, &ctx, req)?
            }
            CMD_TICKET_ASSIGN if allowed(Action::TicketAssign) =>
                handle_ticket_assign(&state.authority, &mut state.portal, &ctx, req)?,
            CMD_TICKET_REPLY if allowed(Action::TicketReply)
                && (req["input"]["visibility"] == "PUBLIC"
                    || (req["input"]["visibility"] == "INTERNAL" && allowed(Action::TicketResolve))) =>
                handle_ticket_reply(&state.authority, &mut state.portal, &ctx, req)?,
            CMD_TICKET_ESCALATE if allowed(Action::TicketEscalate) =>
                handle_ticket_escalate(&state.authority, &mut state.portal, &ctx, req)?,
            CMD_TICKET_CLOSE if allowed(Action::TicketResolve) && allowed(Action::TicketClose) =>
                handle_ticket_close(&state.authority, &mut state.portal, &ctx, req)?,
            CMD_TICKET_REOPEN if allowed(Action::TicketAssign) && allowed(Action::TicketResolve) =>
                handle_ticket_reopen(&state.authority, &mut state.portal, &ctx, req)?,
            CMD_APPEAL_REVIEW if allowed(Action::TicketReview) && allowed(Action::AppealReview) =>
                handle_appeal_review(&state.authority, &mut state.portal, &ctx, req)?,
            _ => return Err(denied()),
        };
        let saved = &mut out.envelope["result"]["ticket"];
        if saved["ticket_id"] != id || saved["tenant_id"] != tenant
            || saved["community_id"] != home.community_id {
            return Err(denied());
        }
        saved["linked_diagnostics"].as_array_mut().ok_or_else(denied)?.retain(|link| {
            command == CMD_TICKET_LINK_DIAGNOSTIC && link["operation_id"] == req["input"]["operation_id"]
                && link["operation_id"].as_str().and_then(|op| diagnostics.get(op))
                    .is_some_and(|(id, _)| link["diagnostic_ref_id"] == id.as_str())
        });
        return Ok(out);
    }
    if command == schedule::SAVE {
        if !can_read_hours {
            return Err(denied());
        }
        return schedule::save(&mut state.portal, &ctx, req, tenant, &home.community_id);
    }
    if command == CMD_TICKET_CREATE {
        return appeals::create(&state.entry, &mut state.portal, &ctx, req,
            |portal| author.dispatch(command, portal, &ctx, req));
    }
    let mut out = author.dispatch(command, &mut state.portal, &ctx, req)?;
    if command == PROJECTION {
        out.envelope["result"]["support_contacts"] = support_contacts(state);
        out.envelope["result"]["support_default_timezone"] = json!(state.platform_settings.defaults.timezone());
        // Only an authorization denial is an explicit false. If the community
        // cannot be verified, keep MY available and omit both queue fields.
        if !queue_authorized || available {
            project_queue_summary(
                &state.portal, tenant, &home.community_id, available, &mut out.envelope["result"],
            );
        }
        appeals::project(&state.entry, &state.portal, &ctx, &mut out.envelope["result"]);
    }
    if command == PROJECTION && can_read_hours {
        out.envelope["result"]["permitted_actions"] =
            json!(["portal.support.self", "portal.support.read", "portal.support.schedule"]);
    } else if command == AVAILABILITY {
        let hours = state.portal.support_hours.get(&home.community_id).ok_or_else(denied)?;
        out.envelope["result"] = schedule::project(&state.authority, &state.portal, hours, now);
    }
    Ok(out)
}

// The MY list remains author-only. Use the same project queue gate as CR-11
// and expose only the aggregate, never other authors' messages on Home.
fn project_queue_summary(
    portal: &PortalState,
    tenant: &str,
    community: &str,
    available: bool,
    result: &mut Value,
) {
    result["project_queue_available"] = json!(available);
    if available {
        let fresh = portal.tickets.values().filter(|t| {
            t.tenant_id == tenant && t.community_id == community
                && t.state == TicketState::Open && t.version == 1
        }).count();
        result["project_queue_new_count"] = json!(fresh);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const LIST: &str = "CR-11.ticket.list.v1";
    const READ: &str = "CR-11.ticket.read.v1";
    const AUTHOR: Author<'static> = Author {
        tenant: "personal",
        community_id: "home",
        can_read_hours: false,
    };

    fn ctx() -> PortalContext<'static> {
        PortalContext {
            subject_id: "owner",
            session_id: "project-session",
            session_purpose: "STANDARD",
            session_expires_at_secs: 200,
            audience_bot_id: "audience",
            locale: "ru",
            correlation_id: "corr",
            now_secs: 100,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }
    fn request(input: Value) -> Value {
        json!({"request_id":"request","scope":{"kind":"TENANT","tenant_id":"personal"},"input":input})
    }
    fn create() -> Value {
        let mut r = request(
            json!({"kind":"GENERAL","community_id":"home","subject_title":"Help","body":"Question"}),
        );
        r["expected_version"] = json!(1);
        r["idempotency_key"] = json!("create");
        r
    }

    #[test]
    fn ft_queue_without_hours_uses_only_its_verified_home() {
        let mut p = PortalState::default();
        let mut hours = super::super::super::model::SupportHoursRecord {
            tenant_id: "other".into(), community_id: "elsewhere".into(), ..Default::default()
        };
        p.support_hours.insert("elsewhere".into(), hours.clone());
        assert!(AUTHOR.queue_community(&p, "personal", "home").is_ok());
        assert!(AUTHOR.queue_community(&p, "personal", "elsewhere").is_err());
        assert!(AUTHOR.queue_community(&p, "other", "home").is_err());
        hours.community_id = "home".into();
        p.support_hours.insert("home".into(), hours);
        assert!(AUTHOR.queue_community(&p, "personal", "home").is_err());
    }

    #[test]
    fn availability_requires_project_permission_and_exact_stored_hours() {
        let mut p = PortalState::default();
        let c = ctx();
        let req = request(json!({"community_id":"home"}));
        let reader = Author {
            can_read_hours: true,
            ..AUTHOR
        };
        let err = reader.dispatch(AVAILABILITY, &mut p, &c, &req).unwrap_err();
        assert_eq!(err, PortalError::not_found("COMMUNITY_NOT_FOUND"));
        p.support_hours.insert(
            "home".into(),
            crate::core_ops::portal::model::SupportHoursRecord {
                tenant_id: "personal".into(),
                community_id: "home".into(),
                timezone: "Europe/Paris".into(),
                schedule_label: "Tuesday".into(),
                available_now: false,
                response_sla_minutes: 240,
                ..Default::default()
            },
        );
        let before = p.clone();
        let unprivileged = AUTHOR.dispatch(PROJECTION, &mut p, &c, &req).unwrap();
        assert_eq!(
            unprivileged.envelope["result"]["permitted_actions"],
            json!(["portal.support.self"])
        );
        let err = AUTHOR.dispatch(AVAILABILITY, &mut p, &c, &req).unwrap_err();
        assert_eq!(err.status, 403);
        let view = reader.dispatch(PROJECTION, &mut p, &c, &req).unwrap();
        assert_eq!(
            view.envelope["result"]["permitted_actions"],
            json!(["portal.support.self", "portal.support.read"])
        );
        let out = reader.dispatch(AVAILABILITY, &mut p, &c, &req).unwrap();
        assert!(!out.mutated);
        assert_eq!(
            out.envelope["result"],
            support_hours_to_wire(&before.support_hours["home"])
        );
        assert_eq!(p, before);
        for (tenant, community) in [("other", "home"), ("personal", "other")] {
            let hours = p.support_hours.get_mut("home").unwrap();
            hours.tenant_id = tenant.into();
            hours.community_id = community.into();
            let err = reader.dispatch(AVAILABILITY, &mut p, &c, &req).unwrap_err();
            assert_eq!(err, PortalError::not_found("COMMUNITY_NOT_FOUND"));
        }
    }

    #[test]
    fn availability_rejects_foreign_scope_and_does_not_unlock_team_access() {
        let mut p = PortalState::default();
        let c = ctx();
        let reader = Author {
            can_read_hours: true,
            ..AUTHOR
        };
        let req = request(json!({"community_id":"home"}));
        let mut foreign = req.clone();
        foreign["scope"]["tenant_id"] = json!("other");
        let mut resource = req.clone();
        resource["scope"]["resource_id"] = json!("other");
        for bad in [
            foreign,
            resource,
            request(json!({"community_id":"other"})),
            request(json!({"community_id":"home","view":"QUEUE"})),
        ] {
            for cmd in [PROJECTION, AVAILABILITY] {
                assert_eq!(
                    reader.dispatch(cmd, &mut p, &c, &bad).unwrap_err().status,
                    403
                );
            }
        }
        let mut expired = ctx();
        expired.session_expires_at_secs = expired.now_secs;
        assert_eq!(
            reader
                .dispatch(AVAILABILITY, &mut p, &expired, &req)
                .unwrap_err()
                .status,
            403
        );
        let mut other = ctx();
        other.subject_id = "other";
        let ticket = AUTHOR
            .dispatch(CMD_TICKET_CREATE, &mut p, &other, &create())
            .unwrap();
        let id = &ticket.envelope["result"]["ticket"]["ticket_id"];
        let view = reader.dispatch(PROJECTION, &mut p, &c, &req).unwrap();
        assert_eq!(view.envelope["result"]["tickets"], json!([]));
        assert!(
            reader
                .dispatch(READ, &mut p, &c, &request(json!({"ticket_id":id})))
                .is_err()
        );
        assert!(
            reader
                .dispatch(
                    LIST,
                    &mut p,
                    &c,
                    &request(json!({"community_id":"home","view":"QUEUE"}))
                )
                .is_err()
        );
        assert!(p.capabilities.is_empty());
    }

    #[test]
    fn home_project_queue_summary_respects_scope_and_access() {
        let mut p = PortalState::default();
        AUTHOR.dispatch(CMD_TICKET_CREATE, &mut p, &ctx(), &create()).unwrap();
        let original = p.tickets.values().next().unwrap().clone();
        for id in ["another", "foreign", "elsewhere", "updated", "assigned"] {
            let mut t = original.clone();
            t.ticket_id = id.into();
            t.author_subject_id = "another".into();
            match id {
                "foreign" => t.tenant_id = "foreign".into(),
                "elsewhere" => t.community_id = "elsewhere".into(),
                "updated" => t.version = 2,
                "assigned" => t.state = TicketState::Assigned,
                _ => {}
            }
            p.tickets.insert(id.into(), t);
        }
        let req = request(json!({"community_id":"home"}));
        let mut out = AUTHOR.dispatch(PROJECTION, &mut p, &ctx(), &req).unwrap();
        let result = &mut out.envelope["result"];
        project_queue_summary(&p, AUTHOR.tenant, "home", false, result);
        assert!(result.get("project_queue_new_count").is_none());
        project_queue_summary(&p, AUTHOR.tenant, "home", true, result);
        assert_eq!(result["project_queue_new_count"], 2);
        assert_eq!(result["tickets"].as_array().unwrap().len(), 1);
        assert_eq!(result["tickets"][0]["ticket_id"], original.ticket_id);
    }

    #[test]
    fn personal_projection_and_reopen_stay_author_only() {
        let mut p = PortalState::default();
        let c = ctx();
        let created = AUTHOR.dispatch(CMD_TICKET_CREATE, &mut p, &c, &create()).unwrap();
        let id = created.envelope["result"]["ticket"]["ticket_id"].as_str().unwrap();
        let projection = "CR-19.portal.projection.v1";
        let req = request(json!({"community_id":"home"}));
        let out = AUTHOR.dispatch(projection, &mut p, &c, &req).unwrap();
        assert_eq!(out.envelope["result"]["tickets"][0]["ticket_id"], id);
        assert_eq!(out.envelope["result"]["permitted_actions"], json!(["portal.support.self"]));
        let mut foreign = ctx();
        foreign.subject_id = "another";
        let other = AUTHOR.dispatch(projection, &mut p, &foreign, &req).unwrap();
        assert_eq!(other.envelope["result"]["tickets"], json!([]));
        assert!(AUTHOR.dispatch(projection, &mut p, &c, &request(json!({"community_id":"foreign"}))).is_err());
        let mut reopen = request(json!({"ticket_id":id,"body":"Follow up"}));
        reopen["idempotency_key"] = json!("again");
        reopen["expected_version"] = json!(1);
        p.tickets.get_mut(id).unwrap().state = TicketState::Closed;
        record_commit_receipt(&mut p, CMD_TICKET_CLOSE, &c, AUTHOR.tenant, id, 1);
        assert!(AUTHOR.dispatch(CMD_TICKET_REOPEN, &mut p, &foreign, &reopen).is_err());
        assert!(AUTHOR.dispatch(CMD_TICKET_REOPEN, &mut p, &c, &reopen).unwrap().mutated);
    }

    #[test]
    fn member_reads_outcome_and_reopens_only_own_recent_ticket() {
        let mut p = PortalState::default();
        let c = ctx();
        let created = member_ticket(AUTHOR, &mut p, &c, CMD_TICKET_CREATE, &create()).unwrap();
        let id = created["ticket"]["ticket_id"].as_str().unwrap();
        let t = p.tickets.get_mut(id).unwrap();
        t.state = TicketState::Closed;
        t.version = 2;
        t.resolution_note = Some("Resolved".into());
        record_commit_receipt(&mut p, CMD_TICKET_CLOSE, &c, AUTHOR.tenant, id, 2);
        let read = request(json!({"ticket_id":id}));
        let view = member_ticket(AUTHOR, &mut p, &c, READ, &read).unwrap();
        assert_eq!(view["ticket"]["resolution_note"], "Resolved");
        assert_eq!(view["ticket"]["can_reopen"], true);
        let mut again = request(json!({"ticket_id":id,"body":"More details"}));
        again["expected_version"] = json!(2);
        again["idempotency_key"] = json!("my-follow-up");
        let mut other = ctx();
        other.subject_id = "another";
        assert!(member_ticket(AUTHOR, &mut p, &other, READ, &read).is_err());
        assert!(member_ticket(AUTHOR, &mut p, &other, CMD_TICKET_REOPEN, &again).is_err());
        let out = member_ticket(AUTHOR, &mut p, &c, CMD_TICKET_REOPEN, &again).unwrap();
        assert_eq!(out["ticket"]["state"], "OPEN");
        assert_eq!(out["ticket"]["messages"][0]["body"], "Resolved");
        assert_eq!(out["ticket"]["messages"][1]["body"], "More details");
        assert_eq!(out["ticket"]["can_reopen"], false);
    }

    #[test]
    fn member_ticket_keeps_only_own_public_messages() {
        let mut p = PortalState::default();
        let c = ctx();
        let run = |p: &mut PortalState, cmd: &str, req: Value| member_ticket(AUTHOR, p, &c, cmd, &req);
        let mut bad = create();
        bad["input"]["kind"] = json!("COMPLAINT");
        assert!(run(&mut p, CMD_TICKET_CREATE, bad).is_err());
        let mut foreign = create();
        foreign["scope"]["tenant_id"] = json!("other");
        assert!(run(&mut p, CMD_TICKET_CREATE, foreign).is_err());
        let created = run(&mut p, CMD_TICKET_CREATE, create()).unwrap();
        let id = created["ticket"]["ticket_id"].as_str().unwrap();
        let t = p.tickets.get_mut(id).unwrap();
        for (visibility, text) in [(TicketMessageVisibility::Internal, "private"),
            (TicketMessageVisibility::Public, "answer")] {
            t.messages.push(TicketMessageRecord {
                message_id: text.into(), author_subject_id: "team".into(), visibility,
                body: text.into(), created_at_secs: 100,
            });
        }
        let mut other = t.clone();
        other.ticket_id = "other".into();
        other.author_subject_id = "another".into();
        p.tickets.insert("other".into(), other);
        assert!(run(&mut p, READ, request(json!({"ticket_id":"other"}))).is_err());
        assert!(run(&mut p, LIST, request(json!({"view":"QUEUE"}))).is_err());
        assert!(run(&mut p, CMD_TICKET_REPLY, create()).is_err());
        let list = run(&mut p, LIST, request(json!({"view":"MY"}))).unwrap();
        let read = run(&mut p, READ, request(json!({"ticket_id":id}))).unwrap();
        assert_eq!(list["tickets"], json!([read["ticket"]]));
        assert_eq!(read["ticket"]["messages"][0]["body"], "answer");
        assert!(!list.to_string().contains("private"));
        let mut reply = request(json!({"ticket_id":id,"visibility":"INTERNAL","body":"follow up"}));
        reply["expected_version"] = created["ticket"]["version"].clone();
        reply["idempotency_key"] = json!("member-reply");
        assert!(run(&mut p, CMD_TICKET_REPLY, reply.clone()).is_err());
        reply["input"]["visibility"] = json!("PUBLIC");
        reply["input"]["ticket_id"] = json!("other");
        assert!(run(&mut p, CMD_TICKET_REPLY, reply.clone()).is_err());
        reply["input"]["ticket_id"] = json!(id);
        let sent = run(&mut p, CMD_TICKET_REPLY, reply).unwrap();
        assert_eq!(sent["ticket"]["messages"][1]["body"], "follow up");
        assert!(!sent.to_string().contains("private"));
        assert!(p.capabilities.is_empty());
    }

    #[test]
    fn author_only_even_with_team_access() {
        let mut p = PortalState::default();
        let c = ctx();
        let created = AUTHOR
            .dispatch(CMD_TICKET_CREATE, &mut p, &c, &create())
            .unwrap();
        assert!(created.mutated && p.capabilities.is_empty());
        let id = created.envelope["result"]["ticket"]["ticket_id"]
            .as_str()
            .unwrap();
        assert!(
            !AUTHOR
                .dispatch(CMD_TICKET_CREATE, &mut p, &c, &create())
                .unwrap()
                .mutated
        );
        p.grant_capabilities("personal", "owner", &[PortalCapability::PortalSupportTeam]);
        let ticket = p.tickets.get_mut(id).unwrap();
        ticket.messages.push(TicketMessageRecord {
            message_id: "internal".into(),
            author_subject_id: "team".into(),
            visibility: TicketMessageVisibility::Internal,
            body: "private".into(),
            created_at_secs: 100,
        });
        ticket.assignee_id = Some("team".into());
        ticket
            .linked_diagnostics
            .push(LinkedDiagnosticRef::default());
        let original = ticket.clone();
        for (key, owner, tenant, community) in [
            ("other", "another", "personal", "home"),
            ("foreign", "owner", "second", "home"),
            ("sibling", "owner", "personal", "elsewhere"),
        ] {
            let mut t = original.clone();
            t.ticket_id = key.into();
            t.author_subject_id = owner.into();
            t.tenant_id = tenant.into();
            t.community_id = community.into();
            p.tickets.insert(key.into(), t);
            let read = request(json!({"ticket_id":key}));
            assert_eq!(
                AUTHOR.dispatch(READ, &mut p, &c, &read).unwrap_err().status,
                404
            );
        }
        let list = request(json!({"community_id":"home","view":"MY"}));
        let out = AUTHOR.dispatch(LIST, &mut p, &c, &list).unwrap();
        let tickets = out.envelope["result"]["tickets"].as_array().unwrap();
        assert_eq!(tickets.len(), 1);
        let read = AUTHOR
            .dispatch(READ, &mut p, &c, &request(json!({"ticket_id":id})))
            .unwrap();
        assert_eq!(tickets[0], read.envelope["result"]["ticket"]);
        assert_eq!(tickets[0]["messages"], json!([]));
        assert_eq!(tickets[0]["linked_diagnostics"], json!([]));
        assert!(tickets[0]["assignee_id"].is_null());
        let mut reply = request(json!({"ticket_id":id,"visibility":"INTERNAL","body":"answer"}));
        reply["idempotency_key"] = json!("reply");
        reply["expected_version"] = json!(1);
        assert!(
            AUTHOR
                .dispatch(CMD_TICKET_REPLY, &mut p, &c, &reply)
                .is_err()
        );
        reply["input"]["visibility"] = json!("PUBLIC");
        let result = AUTHOR
            .dispatch(CMD_TICKET_REPLY, &mut p, &c, &reply)
            .unwrap();
        assert_eq!(
            result.envelope["result"]["ticket"]["messages"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        p.tickets.get_mut(id).unwrap().author_subject_id = "another".into();
        assert_eq!(
            AUTHOR
                .dispatch(CMD_TICKET_CREATE, &mut p, &c, &create())
                .unwrap_err()
                .status,
            404
        );
        assert_eq!(
            AUTHOR
                .dispatch(CMD_TICKET_REPLY, &mut p, &c, &reply)
                .unwrap_err()
                .status,
            404
        );
    }

    #[test]
    fn rejects_unscoped_or_privileged_requests_and_standard_replays() {
        let mut p = PortalState::default();
        let mut c = ctx();
        for (path, value) in [
            ("/scope/tenant_id", "other"),
            ("/scope/kind", "GLOBAL_OWNER"),
            ("/input/community_id", "other"),
            ("/input/kind", "APPEAL"),
        ] {
            let mut bad = create();
            *bad.pointer_mut(path).unwrap() = json!(value);
            assert!(
                AUTHOR
                    .dispatch(CMD_TICKET_CREATE, &mut p, &c, &bad)
                    .is_err()
            );
        }
        for field in ["restriction_id", "topic_resource_id"] {
            let mut bad = create();
            bad["input"][field] = json!("unrelated");
            assert!(
                AUTHOR
                    .dispatch(CMD_TICKET_CREATE, &mut p, &c, &bad)
                    .is_err()
            );
        }
        assert!(
            AUTHOR
                .dispatch(
                    LIST,
                    &mut p,
                    &c,
                    &request(json!({"community_id":"home","view":"QUEUE"}))
                )
                .is_err()
        );
        assert!(
            AUTHOR
                .dispatch(CMD_TICKET_ASSIGN, &mut p, &c, &create())
                .is_err()
        );
        c.session_expires_at_secs = c.now_secs;
        assert!(
            AUTHOR
                .dispatch(CMD_TICKET_CREATE, &mut p, &c, &create())
                .is_err()
        );
        assert!(p.tickets.is_empty() && p.capabilities.is_empty());
        let payload = json!({"ticket_id":"example"});
        assert_ne!(
            TicketAccess::Personal(AUTHOR).digest(CMD_TICKET_REPLY, &payload),
            sha256_payload_hex(CMD_TICKET_REPLY, &payload)
        );
    }
}
