//! Platform read projection over CR-11 project queues. Use the same locked
//! state, authenticated subject, database time and fresh platform context
//! for every page and card. No OP case, JIT or diagnostic payload. Internal notes are staff-only.
use super::*;
use crate::mfa::MfaState;

const PAGE: usize = 20;

#[derive(Deserialize)]
#[serde(tag = "view", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
enum Input {
    Queue {
        #[serde(default)]
        q: String,
        kind: Option<String>,
        state: Option<TicketState>,
        assignment: Option<Assignment>,
        #[serde(default)]
        offset: u32,
    },
    Card {
        tenant_id: String,
        ticket_id: String,
    },
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum Assignment {
    Mine,
    Unassigned,
    Assigned,
}

fn scopes<'a>(state: &'a MfaState, subject: &str, now: i64, context: &Value) -> BTreeSet<&'a str> {
    if !is_valid_opaque_id(subject)
        || context["subject_id"].as_str() != Some(subject)
        || !context["rights"]
            .as_array()
            .is_some_and(|rights| rights.iter().any(|r| r == "registry.read"))
    {
        return BTreeSet::new();
    }
    state
        .authority
        .projects
        .keys()
        .filter(|id| queue::Queue::new(&state.authority, &state.portal, id, now).can_read(subject))
        .map(String::as_str)
        .collect()
}

pub(crate) fn available(state: &MfaState, subject: &str, now: i64, context: &Value) -> bool {
    !scopes(state, subject, now, context).is_empty()
}

fn assignment(t: &SupportTicketRecord, subject: &str) -> &'static str {
    match t.assignee_id.as_deref() {
        None => "UNASSIGNED",
        Some(id) if id == subject => "MINE",
        Some(_) => "ASSIGNED",
    }
}

fn summary(state: &MfaState, t: &SupportTicketRecord, subject: &str, kind: &str) -> Value {
    let name = state
        .ux_home
        .projects
        .get(&t.tenant_id)
        .filter(|h| h.project_id == t.tenant_id && h.community_id == t.community_id)
        .map(|h| h.name.as_str())
        .unwrap_or(&t.tenant_id);
    json!({"ticket_id":t.ticket_id,"tenant_id":t.tenant_id,"project":name,
        "title":t.subject_title,"kind":kind,"state":t.state.as_str(),
        "assignment":assignment(t,subject),"created":t.created_at_secs,"updated":t.updated_at_secs})
}

// Queue access alone never authorizes diagnostic references. Resolve only
// the exact linked pair against the current resource and community.
fn diagnostic_refs(
    state: &MfaState,
    t: &SupportTicketRecord,
    subject: &str,
    now: i64,
) -> Vec<Value> {
    use crate::authority::model::{Action, ResourceStatus, Scope};
    use crate::core_ops::home_projection::subject_has_action;

    t.linked_diagnostics
        .iter()
        .filter_map(|link| {
            let d = state
                .portal
                .redacted_diagnostics
                .get(&link.diagnostic_ref_id)?;
            let resource = state.authority.resources.get(&d.resource_id)?;
            let meta = state.entry.resource_meta.get(&d.resource_id)?;
            if link.visibility != "OP_REDACTED"
                || d.visibility != link.visibility
                || !d.tenant_redacted
                || !d.secrets_stripped
                || d.diagnostic_ref_id != link.diagnostic_ref_id
                || d.operation_id != link.operation_id
                || !is_valid_opaque_id(&d.operation_id)
                || d.tenant_id != t.tenant_id
                || resource.status != ResourceStatus::Active
                || resource.project_id != t.tenant_id
                || resource.id != d.resource_id
                || meta.resource_id != d.resource_id
                || meta.tenant_id != t.tenant_id
                || meta.community_id.as_ref() != Some(&t.community_id)
                || t.topic_resource_id
                    .as_ref()
                    .is_some_and(|id| id != &d.resource_id)
                || d.created_at_secs <= 0
                || d.created_at_secs > now
            {
                return None;
            }
            let scope = Scope::Resource {
                project_id: t.tenant_id.clone(),
                resource_id: d.resource_id.clone(),
            };
            subject_has_action(
                &state.authority,
                subject,
                &scope,
                Action::DiagnosticsRead,
                now,
            )
            .then(|| {
                json!({"operation_id":d.operation_id, "visibility":"OP_REDACTED",
                "created":d.created_at_secs})
            })
        })
        .collect()
}

pub(crate) fn read(
    state: &MfaState,
    subject: &str,
    now: i64,
    context: &Value,
    input: &Value,
) -> Result<Value, PortalError> {
    let allowed = scopes(state, subject, now, context);
    if allowed.is_empty() {
        return Err(PortalError::forbidden("SUPPORT_QUEUE_REQUIRED"));
    }
    let invalid = || PortalError::invalid_request("INVALID_SUPPORT_FILTER");
    let request = serde_json::from_value::<Input>(input.clone()).map_err(|_| invalid())?;
    let portal = &state.portal;
    let visible = |t: &SupportTicketRecord| {
        allowed.contains(t.tenant_id.as_str())
            && ensure_community_in_tenant(portal, &t.tenant_id, &t.community_id).is_ok()
    };
    let complaints: BTreeSet<_> = portal
        .audit_log
        .iter()
        .filter(|a| {
            allowed.contains(a.tenant_id.as_str())
                && a.command_id == appeals::CATEGORY
                && a.outcome_state == "COMPLAINT"
        })
        .map(|a| {
            (
                a.tenant_id.as_str(),
                a.target_id.as_str(),
                a.actor_id.as_str(),
            )
        })
        .collect();
    let category = |t: &SupportTicketRecord| {
        if t.kind == TicketKind::General
            && complaints.contains(&(
                t.tenant_id.as_str(),
                t.ticket_id.as_str(),
                t.author_subject_id.as_str(),
            ))
        {
            "COMPLAINT"
        } else {
            t.kind.as_str()
        }
    };
    match request {
        Input::Card {
            tenant_id,
            ticket_id,
        } => {
            let t = portal
                .tickets
                .get(&ticket_id)
                .filter(|t| t.ticket_id == ticket_id && t.tenant_id == tenant_id && visible(t))
                .ok_or_else(|| PortalError::not_found("TICKET_NOT_FOUND"))?;
            let mut card = summary(state, t, subject, category(t));
            let queue = queue::Queue::new(&state.authority, portal, &tenant_id, now);
            let mut candidates = if matches!(
                t.state,
                TicketState::Open | TicketState::Reopened | TicketState::Assigned
            ) {
                queue.candidates(subject)?
            } else {
                BTreeSet::new()
            };
            if let Some(current) = t.assignee_id.as_deref() {
                candidates.remove(current);
            }
            // Same projection and locked clock as CR-11.ticket.get_availability.
            // Legacy labels and available_now alone cannot establish a window.
            card["hours"] = portal
                .support_hours
                .get(&t.community_id)
                .filter(|h| h.tenant_id == t.tenant_id && h.community_id == t.community_id)
                .map(|h| schedule::project(&state.authority, portal, h, now))
                .filter(|h| matches!(h["window_state"].as_str(), Some("OPEN" | "CLOSED")))
                .map(|h| {
                    json!({
                        "policy_version":h["policy_version"], "window_state":h["window_state"],
                        "days":h["days"], "start":h["start"], "end":h["end"],
                        "time_zone":h["timezone"], "next_window_start":h["next_window_start"],
                        "checked_at":now
                    })
                })
                .unwrap_or(Value::Null);
            card["version"] = json!(t.version);
            card["assignees"] = json!(candidates);
            let staff = t.author_subject_id != subject;
            let active = staff
                && matches!(
                    t.state,
                    TicketState::Open | TicketState::Assigned | TicketState::Reopened
                );
            if t.escalated_queue_id.as_deref() == Some(PROJECT_ESCALATION) {
                card["escalated_queue_id"] = json!(PROJECT_ESCALATION);
            } else if active && t.escalated_queue_id.is_none() && queue.can_escalate(subject, t) {
                card["escalation_target"] = json!(PROJECT_ESCALATION);
            }
            card["can_reply"] = json!(active && queue.can_reply(subject, false));
            card["can_note"] = json!(active && queue.can_reply(subject, true));
            card["can_close"] = json!(active && queue.can_close(subject, t) && has_review(t));
            card["can_reopen"] = json!(
                staff
                    && t.state == TicketState::Closed
                    && queue.can_reopen(subject)
                    && recent_closure(portal, t, now).is_some()
            );
            if staff {
                card["diagnostics"] = json!(diagnostic_refs(state, t, subject, now));
                card["notes"] = json!(
                    t.messages
                        .iter()
                        .filter(|m| m.visibility == TicketMessageVisibility::Internal)
                        .map(|m| &m.body)
                        .collect::<Vec<_>>()
                );
            }
            card["messages"] = json!(t.messages.iter()
                .filter(|m| m.visibility == TicketMessageVisibility::Public)
                .map(|m| json!({"body":m.body,"customer":m.author_subject_id == t.author_subject_id, "created":m.created_at_secs}))
                .collect::<Vec<_>>());
            card["body"] = json!(t.body);
            card["resolution"] = json!(t.resolution_note);
            Ok(json!({"subject_id":subject,"card":card}))
        }
        Input::Queue {
            q,
            kind,
            state: filter,
            assignment: assigned,
            offset,
        } => {
            if q.chars().count() > 128
                || q.chars().any(char::is_control)
                || !matches!(
                    kind.as_deref(),
                    None | Some("GENERAL" | "COMPLAINT" | "APPEAL")
                )
            {
                return Err(invalid());
            }
            let needle = q.trim().to_lowercase();
            let mut rows: Vec<_> = portal
                .tickets
                .iter()
                .filter_map(|(key, t)| {
                    if key != &t.ticket_id
                        || !visible(t)
                        || filter.is_some_and(|v| t.state != v)
                        || kind.as_deref().is_some_and(|k| k != category(t))
                        || !match assigned {
                            None => true,
                            Some(Assignment::Mine) => t.assignee_id.as_deref() == Some(subject),
                            Some(Assignment::Assigned) => t.assignee_id.is_some(),
                            Some(Assignment::Unassigned) => t.assignee_id.is_none(),
                        }
                    {
                        return None;
                    }
                    if !needle.is_empty()
                        && ![&t.ticket_id, &t.subject_title, &t.tenant_id]
                            .iter()
                            .any(|s| s.to_lowercase().contains(&needle))
                    {
                        return None;
                    }
                    Some(t)
                })
                .collect();
            rows.sort_unstable_by(|a, b| {
                b.updated_at_secs
                    .cmp(&a.updated_at_secs)
                    .then_with(|| a.ticket_id.cmp(&b.ticket_id))
            });
            let total = rows.len();
            let items: Vec<_> = rows
                .into_iter()
                .skip(offset as usize)
                .take(PAGE)
                .map(|t| summary(state, t, subject, category(t)))
                .collect();
            Ok(
                json!({"subject_id":subject,"items":items,"total":total,"offset":offset,"limit":PAGE}),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registry_alone_is_not_ticket_access_and_revocation_blocks_card() {
        let mut state = MfaState::default();
        crate::core_ops::browser_session::ensure_synthetic_dev25_fixtures(&mut state);
        let who = "subj-dev25-mod";
        let now = super::super::super::model::DEV36_SEED_TS_SECS + 60;
        let ctx = json!({"subject_id":who,"rights":["registry.read"]});
        let card = json!({"view":"CARD","tenant_id":"proj-alpha","ticket_id":"one"});
        for (id, tenant, community) in [
            ("one", "proj-alpha", "comm-alpha"),
            ("other", "proj-beta", "comm-beta"),
        ] {
            state.portal.tickets.insert(
                id.into(),
                SupportTicketRecord {
                    ticket_id: id.into(),
                    tenant_id: tenant.into(),
                    community_id: community.into(),
                    author_subject_id: "author".into(),
                    subject_title: "Help".into(),
                    body: "only on card".into(),
                    messages: vec![TicketMessageRecord {
                        visibility: TicketMessageVisibility::Internal,
                        body: "hidden".into(),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            );
        }
        let page = read(
            &state,
            who,
            now,
            &ctx,
            &json!({"view":"QUEUE","q":"HELP","assignment":"UNASSIGNED"}),
        )
        .unwrap();
        assert_eq!(page["total"], 1);
        assert!(!page.to_string().contains("only on card"));
        let detail = read(&state, who, now, &ctx, &card).unwrap();
        assert_eq!(detail["card"]["body"], "only on card");
        assert_eq!(detail["card"]["notes"], json!(["hidden"]));
        assert_eq!(detail["card"]["messages"], json!([]));
        state
            .portal
            .tickets
            .get_mut("one")
            .unwrap()
            .author_subject_id = who.into();
        let own = read(&state, who, now, &ctx, &card).unwrap();
        assert!(!own.to_string().contains("hidden"));
        assert_eq!(own["card"]["can_note"], false);
        assert!(own["card"].get("escalation_target").is_none());
        assert!(own["card"].get("diagnostics").is_none());
        assert!(
            read(
                &state,
                who,
                now,
                &ctx,
                &json!({"view":"CARD","tenant_id":"proj-beta","ticket_id":"other"})
            )
            .is_err()
        );
        assert!(
            read(
                &state,
                who,
                now,
                &json!({"subject_id":who,"rights":[]}),
                &card
            )
            .is_err()
        );
        state
            .portal
            .revoke_capability("proj-alpha", who, PortalCapability::PortalSupportTeam);
        assert!(read(&state, who, now, &ctx, &card).is_err());
    }
}
