use super::*;
use crate::core_ops::spaces::{
    self,
    model::{SpaceCapability, SpaceKind, SpaceResourceRecord, MAX_INTEREST_TAGS},
    SpaceContext,
};

const OP: &str = "ft.projects.create_space.v1";

fn operation_key(value: &str) -> Result<String> {
    if value.len() != 36
        || !value.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            14 => matches!(b, b'1'..=b'8'),
            19 => matches!(b.to_ascii_lowercase(), b'8' | b'9' | b'a' | b'b'),
            _ => b.is_ascii_hexdigit(),
        })
    {
        return Err(INVALID);
    }
    Ok(value.to_ascii_lowercase())
}

pub(super) fn insert(
    state: &mut MfaState,
    ctx: &SpaceContext<'_>,
    project: &str,
    name: &str,
    tags: Vec<String>,
) -> Result<(Value, Option<&'static str>)> {
    let owner = ctx.subject_id;
    let now = ctx.now_secs;
    verify_personal(state, owner, project, ctx.audience_bot_id, now)?;
    spaces::authz::require_space_capability(
        &state.authority,
        &state.spaces,
        project,
        owner,
        SpaceCapability::AccessManage,
        now,
    )
    .map_err(|_| DENIED)?;
    let community = owned(state, owner, project, now)?.community_id.clone();
    let key = operation_key(ctx.idempotency_key.ok_or(INVALID)?)?;
    let (name, _) = card::fields(name, "")?;
    if name.contains(['<', '>']) || tags.len() > MAX_INTEREST_TAGS {
        return Err(INVALID);
    }
    let mut interest_tags = Vec::new();
    for raw in tags {
        let tag = raw.trim().to_ascii_lowercase();
        if tag.is_empty()
            || tag.chars().count() > 64
            || raw.contains(['<', '>'])
            || raw.chars().any(char::is_control)
        {
            return Err(INVALID);
        }
        if !interest_tags.contains(&tag) {
            interest_tags.push(tag);
        }
    }
    let digest = spaces::sha256_payload_hex(OP, &json!([project, community, name, interest_tags]));
    let spaces = &mut state.spaces;
    if let Some(previous) =
        spaces::check_idempotency(spaces, OP, owner, &key, &digest).map_err(|_| CONFLICT)?
    {
        return Ok((previous, None));
    }
    let id = fresh("ft-space")?;
    if spaces.resources.contains_key(&id) {
        return Err(CONFLICT);
    }
    let result = json!({"resource_id": id, "name": name});
    spaces.resources.insert(
        id.clone(),
        SpaceResourceRecord {
            resource_id: id.clone(),
            tenant_id: project.into(),
            community_id: community,
            name: name.into(),
            description: String::new(),
            kind: SpaceKind::AppSection,
            acl_scope: "APP_ACL".into(),
            navigation_only: false,
            interest_tags,
            parent_resource_id: None,
            topic_thread_id: None,
            created_at_secs: now,
            updated_at_secs: now,
        },
    );
    spaces::store_idempotency(spaces, OP, owner, &key, digest, result.clone(), now);
    spaces::record_commit_receipt(spaces, OP, ctx, project, &id, 1);
    spaces::push_audit_event(spaces, ctx, OP, project, &id, "CREATED");
    Ok((result, Some(OP)))
}

#[test]
fn create_space_replay() {
    let mut s = MfaState::default();
    let owner = "subj-tg-42";
    let cmd = Command::Create {
        name: "Owner".into(),
        description: String::new(),
        expected_version: 0,
        idempotency_key: "k".into(),
    };
    let id = apply(&mut s, owner, cmd, 10).unwrap().0["created_project_id"]
        .as_str()
        .unwrap()
        .to_owned();
    personal::remember_creation(&mut s, &id, owner, "parent", "bot", 10).unwrap();
    activate_personal(&mut s, owner, &id, 1, 11).unwrap();
    let key = "6165fb39-7303-49ff-93df-13ec07cecc78";
    let ctx = SpaceContext {
        subject_id: owner,
        session_id: "child",
        session_purpose: "STANDARD",
        session_expires_at_secs: 900,
        audience_bot_id: "bot",
        locale: "ru",
        correlation_id: key,
        now_secs: 12,
        idempotency_key: Some(key),
        expected_version: None,
        security_references: None,
    };
    assert!(operation_key("not-a-uuid").is_err());
    let run = |s: &mut MfaState, p: &str, name: &str| {
        insert(s, &ctx, p, name, vec![" Art ".into(), "art".into()])
    };
    assert!(run(&mut s, "other", "Club").is_err());
    let (result, op) = run(&mut s, &id, "Club").unwrap();
    assert_eq!(op, Some(OP));
    let row = &s.spaces.resources[result["resource_id"].as_str().unwrap()];
    assert_eq!(row.kind, SpaceKind::AppSection);
    assert_eq!(row.interest_tags, ["art"]);
    assert!(s.spaces.grants.is_empty());
    let snapshot = s.spaces.clone();
    assert_eq!(run(&mut s, &id, "Club"), Ok((result, None)));
    assert_eq!(run(&mut s, &id, "Changed"), Err(CONFLICT));
    assert_eq!(s.spaces, snapshot);
    s.spaces
        .revoke_capability(&id, owner, SpaceCapability::AccessManage);
    assert_eq!(run(&mut s, &id, "Club"), Err(DENIED));
}
