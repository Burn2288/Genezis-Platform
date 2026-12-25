//! Author-only operator-v1 support. The browser must resolve ft_scoped_actor
//! from the current parent cookie in this same locked UOW before dispatch.
use super::*;
use crate::{
    core_ops::ft_projects,
    identity::{
        session::{SessionPurpose, SessionScopeKind},
        store::{DbUtc, IdentityUnitOfWork},
    },
    mfa::{MfaState, shared::VerifiedActor},
};

#[derive(Clone, Copy)]
pub(super) struct Author<'a> {
    tenant: &'a str,
    community_id: &'a str,
}

impl Author<'_> {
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
            || t.kind != TicketKind::General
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
        if command == "CR-19.portal.projection.v1" {
            let id = req["request_id"].as_str().filter(|s| is_valid_opaque_id(s)).ok_or_else(denied)?;
            if *req != json!({"request_id": id, "scope": {"kind":"TENANT","tenant_id":self.tenant},
                "input":{"community_id":self.community_id}}) {
                return Err(denied());
            }
            let mut list = req.clone();
            list["input"]["view"] = json!("MY");
            let mut out = self.dispatch("CR-11.ticket.list.v1", portal, ctx, &list)?;
            let data = &mut out.envelope["result"];
            data["subject_id"] = json!(ctx.subject_id);
            data["tenant_id"] = json!(self.tenant);
            data["state_version"] = json!(portal.version.max(1));
            data["permitted_actions"] = json!(["portal.support.self"]);
            for key in ["diagnostic_refs", "redacted_diagnostics", "appealable_restrictions", "op_cases", "jit_grants"] {
                data[key] = json!([]);
            }
            return Ok(out);
        }
        let mut out = match command {
            CMD_TICKET_CREATE
                if req.pointer("/input/kind").and_then(Value::as_str) == Some("GENERAL")
                    && req.pointer("/input/restriction_id").is_none()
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
            tickets.retain(|t| t["kind"] == "GENERAL");
            tickets.iter_mut().for_each(strip);
        }
        Ok(out)
    }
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
    ft_projects::verify_personal(state, actor.subject_id(), tenant, actor.audience(), now)
        .map_err(|_| denied())?;
    authz::ensure_tenant_visible(
        &state.authority,
        &state.portal,
        tenant,
        actor.subject_id(),
        now,
    )?;
    let home = state.ux_home.projects.get(tenant).ok_or_else(denied)?;
    let author = Author {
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
    author.dispatch(command, &mut state.portal, &ctx, req)
}

#[cfg(test)]
mod tests {
    use super::*;
    const LIST: &str = "CR-11.ticket.list.v1";
    const READ: &str = "CR-11.ticket.read.v1";
    const AUTHOR: Author<'static> = Author {
        tenant: "personal",
        community_id: "home",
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
        assert!(AUTHOR.dispatch(CMD_TICKET_REOPEN, &mut p, &foreign, &reopen).is_err());
        assert!(AUTHOR.dispatch(CMD_TICKET_REOPEN, &mut p, &c, &reopen).unwrap().mutated);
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
