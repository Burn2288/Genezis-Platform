//! FT-only lifecycle overlay. Never change D2 membership, grants or provider records.
use super::*;
use crate::core_ops::management_ops::OperationLogRecord;
use crate::effect_outbox::model::OperationStatus;

pub(crate) fn is_archived(state: &MfaState, id: &str) -> bool {
    state.ft_projects.archived.contains_key(id)
}

pub(crate) fn external_allowed(
    state: &MfaState,
    id: &str,
    resource: &str,
    created: i64,
    now: i64,
) -> bool {
    if is_archived(state, id) {
        return false;
    }
    let Some(at) = state.ft_projects.restored.get(id) else {
        return true;
    };
    // Only positive, fresh control evidence obtained after restoration counts.
    created > *at
        && created <= now
        && state
            .management_ops
            .resources
            .get(resource)
            .is_some_and(|r| {
                r.tenant_id == id
                    && r.resource_id == resource
                    && r.state == "ACTIVE"
                    && r.reason_code.as_deref() == Some("LIVE_TELEGRAM_ADMIN_OBSERVED")
                    && r.is_administrator == Some(true)
                    && r.evidence_id.as_deref().is_some_and(|v| !v.is_empty())
                    && r.observed_at
                        .as_ref()
                        .and_then(|v| chrono::DateTime::parse_from_rfc3339(v).ok())
                        .is_some_and(|v| {
                            v.timestamp() > *at
                                && (0..300).contains(&now.saturating_sub(v.timestamp()))
                        })
            })
}

pub(super) fn project(state: &MfaState, owner: &str, audience: &str, now: i64, result: &mut Value) {
    let mut archived = Vec::new();
    for (id, at) in &state.ft_projects.archived {
        let Ok(home) = personal::card_home(state, owner, id, audience, now) else {
            continue;
        };
        if home.state != HomeProjectState::Active {
            continue;
        }
        let mut item = json!({"project_id":id,"community_id":home.community_id,"state":"ARCHIVED",
            "name":home.name,"archived_at":at,"description":state.ux_home.communities[&home.community_id].description,
            "locale":home.default_locale,"version":home.version});
        card::activity(state, home, now, &mut item);
        archived.push(item);
    }
    result["archived_projects"] = json!(archived);
    if let Some(items) = result["projects"].as_array_mut() {
        for item in items {
            let Some(id) = item["project_id"].as_str() else {
                continue;
            };
            if state.ft_projects.restored.contains_key(id) {
                let pending = state.byob.bindings.values().any(|b| {
                    b.project_id == id
                        && b.status == crate::byob::model::BindingStatus::Active
                        && !external_allowed(state, id, &b.primary_resource_id, now, now)
                });
                item["recheck_required"] = json!(pending);
            }
        }
    }
}

pub(super) fn change(
    state: &mut MfaState,
    owner: &str,
    audience: &str,
    id: &str,
    expected: u64,
    restore: bool,
    now: i64,
) -> Result<(Value, Option<&'static str>)> {
    let home = personal::card_home(state, owner, id, audience, now)?;
    if home.state != HomeProjectState::Active {
        return Err(DENIED);
    }
    let ws = state.ft_projects.owners.get(owner).ok_or(DENIED)?;
    if ws.version != expected
        || is_archived(state, id) != restore
        || (!restore && ws.selected.as_deref() != Some(id))
        || state
            .ft_projects
            .archived
            .get(id)
            .is_some_and(|at| *at > now)
        || state
            .ft_projects
            .restored
            .get(id)
            .is_some_and(|at| *at > now)
        || state.ft_commands.sending(id, now)
        || state.migration.ft_notices.values().any(|n| {
            n.coordinates.project_id == id
                && n.confirmed_at.is_none()
                && n.attempted_at
                    .is_some_and(|at| now.saturating_sub(at) < 120)
        })
        || state.effect_outbox.effects.values().any(|e| {
            e.authority.coordinates.project_id == id
                && state
                    .effect_outbox
                    .operations
                    .get(&e.operation_id)
                    .is_none_or(|op| op.status == OperationStatus::Running)
        })
    {
        return Err(CONFLICT);
    }
    let version = expected.checked_add(1).ok_or(CONFLICT)?;
    let op = fresh("ft-lifecycle")?;
    if state.management_ops.operations.contains_key(&op) {
        return Err(CONFLICT);
    }
    let observed_at = chrono::DateTime::<chrono::Utc>::from_timestamp(now, 0)
        .ok_or(INVALID)?
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let nav = &mut state.ft_projects;
    let ws = nav.owners.get_mut(owner).ok_or(DENIED)?;
    ws.version = version;
    if ws.selected.as_deref() == Some(id) {
        ws.selected = None;
    }
    nav.transfer_sessions.retain(|_, s| s.project != id);
    nav.sessions.retain(|_, s| s.project != id);
    nav.group_checks.retain(|_, g| g.project != id);
    let (cmd, status) = if restore {
        nav.archived.remove(id);
        nav.restored.insert(id.into(), now);
        ("FT.projects.restore.v1", "ACTIVE")
    } else {
        nav.archived.insert(id.into(), now);
        ("FT.projects.archive.v1", "ARCHIVED")
    };
    state.management_ops.operations.insert(
        op.clone(),
        OperationLogRecord {
            operation_id: op.clone(),
            tenant_id: id.into(),
            resource_id: None,
            command_id: cmd.into(),
            actor_subject_id: owner.into(),
            state: "SUCCEEDED".into(),
            local_state: status.into(),
            external_state: "NOT_REQUIRED".into(),
            last_confirmed_observation: None,
            scoped_reason: "Owner changed personal project lifecycle.".into(),
            correlation_id: op,
            reason_code: format!("FT_PROJECT_{status}"),
            observed_at,
            created_at_secs: now,
        },
    );
    Ok((view(state, owner, now), Some(cmd)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_fresh_observations_and_post_restore_events() {
        let mut s = MfaState::default();
        s.ft_projects.restored.insert("p".into(), 14);
        s.management_ops.resources.insert("r".into(),serde_json::from_value(json!({
            "resource_id":"r","tenant_id":"p","community_id":"c","name":"Club",
            "resource_type":"GROUP","kind":"GROUP","role":"PRIMARY","state":"ACTIVE",
            "is_administrator":true,"evidence_id":"verified","reason_code":"LIVE_TELEGRAM_ADMIN_OBSERVED",
            "observed_at":"1970-01-01T00:00:15Z","guard_capability":"CAPABLE","guard_assignment":"UNASSIGNED",
            "version":1,"created_at_secs":9,"updated_at_secs":15
        })).unwrap());
        assert!(!external_allowed(&s, "p", "r", 14, 16));
        assert!(external_allowed(&s, "p", "r", 15, 16));
        assert!(!external_allowed(&s, "p", "r", 16, 315));
        s.ft_projects.archived.insert("p".into(), 16);
        assert!(!external_allowed(&s, "p", "r", 16, 16));
        assert!(archived_scope(
            &s,
            &json!({"scope":{"kind":"TENANT","tenant_id":"p"}})
        ));
        assert!(!archived_scope(
            &s,
            &json!({"scope":{"kind":"TENANT","tenant_id":"other"}})
        ));
    }

    #[test]
    fn archive_restore_owner_scope_and_fence() {
        let mut s = MfaState::default();
        let owner = "subj-tg-42";
        let (w, _) = apply(
            &mut s,
            owner,
            Command::Create {
                name: "Club".into(),
                description: "Keep".into(),
                expected_version: 0,
                idempotency_key: "k".into(),
            },
            10,
        )
        .unwrap();
        let id = w["created_project_id"].as_str().unwrap();
        personal::remember_creation(&mut s, id, owner, "s", "bot-1", 10).unwrap();
        assert!(change(&mut s, owner, "bot-1", id, 1, false, 10).is_err());
        activate_personal(&mut s, owner, id, 1, 11).unwrap();
        let version = s.ft_projects.owners[owner].version;
        assert!(change(&mut s, "subj-tg-43", "bot-1", id, version, false, 12).is_err());
        assert!(change(&mut s, owner, "bot-2", id, version, false, 12).is_err());
        assert!(change(&mut s, owner, "bot-1", id, version - 1, false, 12).is_err());
        let auth = json!(s.authority);
        let (mut v, _) = change(&mut s, owner, "bot-1", id, version, false, 12).unwrap();
        project(&s, owner, "bot-1", 12, &mut v);
        assert!(v["selected_project_id"].is_null());
        assert_eq!(v["projects"], json!([]));
        assert_eq!(v["archived_projects"][0]["description"], "Keep");
        assert!(!external_allowed(&s, id, "r", 13, 13));
        assert!(verify_personal(&s, owner, id, "bot-1", 13).is_err());
        assert!(
            apply(
                &mut s,
                owner,
                Command::Switch {
                    project_id: id.into(),
                    expected_version: version + 1
                },
                13
            )
            .is_err()
        );
        assert!(change(&mut s, owner, "bot-1", id, version, true, 14).is_err());
        let (v, _) = change(&mut s, owner, "bot-1", id, version + 1, true, 14).unwrap();
        assert_eq!(v["projects"][0]["project_id"], id);
        assert!(v["selected_project_id"].is_null());
        assert_eq!(auth, json!(s.authority));
        assert!(!external_allowed(&s, id, "r", 13, 15));
        assert!(!external_allowed(&s, id, "r", 15, 15));
        assert!(external_allowed(&s, "other", "r", 15, 15));
        assert!(verify_personal(&s, owner, id, "bot-1", 15).is_ok());
    }
}
