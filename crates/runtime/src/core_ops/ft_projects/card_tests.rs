use super::*;

const OWNER: &str = "subj-tg-42";
fn read(s: &MfaState) -> Value {
    let mut data = view(s, OWNER, 30);
    project(s, OWNER, "app", 30, &mut data);
    data
}

#[test]
fn personal_card_roundtrip_draft_activation_edit_and_isolation() {
    let mut s = MfaState::default();
    let create = |description: &str| {
        serde_json::from_value::<Command>(json!({
            "op":"create","name":" Клуб ","description": description,
            "expected_version":0,"idempotency_key":"first"
        }))
        .unwrap()
    };
    let (created, _) = apply(&mut s, OWNER, create(" Встречи "), 10).unwrap();
    let id = created["created_project_id"].as_str().unwrap();
    personal::remember_creation(&mut s, id, OWNER, "parent", "app", 10).unwrap();
    assert_eq!(read(&s)["projects"][0]["description"], "Встречи");
    assert_eq!(
        apply(&mut s, OWNER, create("other"), 11).unwrap_err(),
        CONFLICT
    );
    edit(&mut s, OWNER, "app", 12, id, 1, "Черновик", "Текст").unwrap();
    activate_personal(&mut s, OWNER, id, 2, 13).unwrap();
    personal::ensure_editor(&mut s, OWNER, id, 13).unwrap();
    edit(&mut s, OWNER, "app", 14, id, 3, " Книги ", " Раз\nДва ").unwrap();
    let mut restored: MfaState = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
    let data = read(&restored);
    let card = &data["projects"][0];
    assert_eq!(data["version"], 4);
    assert_eq!(card["name"], "Книги");
    assert_eq!(card["description"], "Раз\nДва");
    assert_eq!(card["step"], "resource");
    assert_eq!(restored.project_team.projects[id].name, "Книги");
    assert_eq!(
        restored.onboarding.communities[card["community_id"].as_str().unwrap()].description,
        "Раз\nДва"
    );
    assert_eq!(view(&restored, "subj-tg-43", 30)["projects"], json!([]));
    for (owner, audience, version, code) in [
        (OWNER, "app", 3, CONFLICT),
        (OWNER, "other", 4, DENIED),
        ("subj-tg-43", "app", 4, DENIED),
    ] {
        assert_eq!(
            edit(&mut restored, owner, audience, 20, id, version, "No", ""),
            Err(code)
        );
    }
    assert_eq!(read(&restored), data);
    restored.authority.grants.clear();
    assert_eq!(
        edit(&mut restored, OWNER, "app", 22, id, 4, "No", ""),
        Err(DENIED)
    );
    assert!(read(&restored)["projects"][0].get("description").is_none());
    assert!(fields("  ", "").is_err());
    assert!(fields(&"ы".repeat(121), "").is_err());
    assert!(fields("A", &"я".repeat(2049)).is_err());
    assert!(fields("A", "bad\0value").is_err());
}

#[test]
fn personal_card_activity_scope_and_recovery() {
    use crate::authority::model::{Resource, ResourceStatus};
    let mut s = MfaState::default();
    let cmd = serde_json::from_value(
        json!({"op":"create","name":"Club","expected_version":0,"idempotency_key":"activity"}),
    )
    .unwrap();
    let (created, _) = apply(&mut s, OWNER, cmd, 10).unwrap();
    let id = created["created_project_id"].as_str().unwrap();
    personal::remember_creation(&mut s, id, OWNER, "parent", "app", 10).unwrap();
    assert_eq!(
        read(&s)["projects"][0]["recent_events"],
        json!([{"kind":"created","at":10}])
    );
    activate_personal(&mut s, OWNER, id, 1, 12).unwrap();
    edit(&mut s, OWNER, "app", 13, id, 2, "New", "").unwrap();
    let cid = &s.ux_home.projects[id].community_id;
    for (key, community, status) in [
        ("one", cid.as_str(), "REJECTED"),
        ("other", "foreign", "UNKNOWN"),
        ("pending", cid.as_str(), "STAGED"),
        ("outside", "foreign", "STAGED"),
        ("disabled", cid.as_str(), "STAGED"),
    ] {
        s.authority.resources.insert(
            key.into(),
            Resource {
                id: key.into(),
                project_id: id.into(),
                status: ResourceStatus::Staged,
                version: 1,
            },
        );
        s.management_ops.resources.insert(key.into(),serde_json::from_value(json!({
        "resource_id":key,"tenant_id":id,"community_id":community,"name":key,"resource_type":"GROUP",
        "kind":"TELEGRAM_GROUP","role":"PRIMARY","state":status,"guard_capability":"UNKNOWN","guard_assignment":"UNASSIGNED",
        "version":1,"created_at_secs":14,"updated_at_secs":15,"provider_chat_id":"private"
        })).unwrap());
    }
    s.authority.resources.get_mut("disabled").unwrap().status = ResourceStatus::Disabled;
    let mut foreign = s.management_ops.operations.values().next().unwrap().clone();
    foreign.operation_id = "foreign".into();
    foreign.tenant_id = "foreign".into();
    foreign.created_at_secs = 20;
    s.management_ops
        .operations
        .insert("foreign".into(), foreign);
    let data = read(&s);
    let card = &data["projects"][0];
    assert_eq!(
        card["recent_events"],
        json!([{"kind":"edited","at":13},{"kind":"activated","at":12},{"kind":"created","at":10}])
    );
    assert_eq!(
        card["problem_resources"],
        json!([{"name":"one","group":true,"reason":"unconfirmed"}])
    );
    s.management_ops.resources.get_mut("one").unwrap().state = "VERIFIED".into();
    assert_eq!(read(&s)["projects"][0]["problem_resources"], json!([]));
    let pending = &read(&s)["projects"][0];
    assert_eq!(pending["pending_connection_count"], 1);
    assert_eq!(pending["primary_connection_pending"], true);
    assert!(!pending.to_string().contains("private"));
    s.management_ops.resources.get_mut("pending").unwrap().role = "SECONDARY".into();
    let secondary = &read(&s)["projects"][0];
    assert_eq!(secondary["pending_connection_count"], 1);
    assert_eq!(secondary["primary_connection_pending"], false);
    s.management_ops.resources.get_mut("pending").unwrap().state = "VERIFIED".into();
    assert_eq!(read(&s)["projects"][0]["pending_connection_count"], 0);
    s.authority.grants.clear();
    assert!(read(&s)["projects"][0].get("pending_connection_count").is_none());
    assert!(read(&s)["projects"][0].get("recent_events").is_none());
}
