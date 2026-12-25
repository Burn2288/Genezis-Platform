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
