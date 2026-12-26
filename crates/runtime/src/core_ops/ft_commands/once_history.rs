//! One-shot polling never moves Telegram's offset. Inspect earlier calls only
//! when the same participant already received a confirmed reply in this group.
use super::*;

impl Once {
    pub(crate) fn earlier_call(&self, row: &Value, owner: u64) -> bool {
        let Some(id) = row["message"]["message_id"].as_i64() else { return false };
        self.sender_uid.is_some_and(|sender| sender > 0 && sender != owner)
            && id > 0 && id < self.message_id && self.matches_call(row, owner, id)
    }

    pub(super) fn check_history(
        &self, commands: &CommandState, rows: &[&Value], current: &Value, owner: u64,
    ) -> Result<()> {
        if rows.is_empty() { return Ok(()); }
        let held = "FT_UPDATE_HELD";
        let latest = commands.latest(&self.target, "/ftcheck").ok_or(held)?;
        let current_id = current["update_id"].as_u64().ok_or(held)?;
        if latest.operation_id != self.revision || !matches!(latest.version, 4 | 5)
            || latest.actor != self.actor || rows.len() > 2 {
            return Err(held);
        }
        let mut previous = (0, 0, 2);
        for row in rows {
            let id = row["update_id"].as_u64().ok_or(held)?;
            let message = row["message"]["message_id"].as_i64().ok_or(held)?;
            if !self.earlier_call(row, owner) || id <= previous.0 || id >= current_id
                || message <= previous.1 {
                return Err(held);
            }
            let key = format!("{}:{id}", self.target.bot_id);
            let receipt = commands.deliveries.get(&key).ok_or(held)?;
            let rev = commands.revisions.iter().find(|r| r.operation_id == receipt.revision_id)
                .ok_or(held)?;
            if receipt.update_id != id || receipt.status != Phase::Success
                || !receipt.message_id.is_some_and(|reply| reply > 0)
                || !receipt.finished_at.is_some_and(|end| end >= receipt.started_at)
                || rev.target != self.target || rev.actor != self.actor || rev.name != "/ftcheck"
                || rev.op != Op::Save || !rev.enabled || !rev.buttons.is_empty()
                || rev.version <= previous.2 || rev.version >= latest.version {
                return Err(held);
            }
            previous = (id, message, rev.version);
        }
        Ok(())
    }
}

#[test]
fn ft_once_history_requires_same_sender_and_confirmed_earlier_revision() {
    let mut state = CommandState::default();
    let t = super::tests::target_fixture();
    let actor = "subj-tg-11";
    let change = |s: &mut CommandState, version, op| {
        s.change(t.clone(), actor, Request {
            op, project_id: t.project_id.clone(), resource_id: t.resource_id.clone(),
            binding_id: t.binding_id.clone(), name: Some("/ftcheck".into()),
            reply: (op == Op::Save).then(|| format!("answer {version}")),
            buttons: None, expected_version: Some(version),
        }, 10).unwrap();
    };
    change(&mut state, 0, Op::Save);
    change(&mut state, 1, Op::Enable);
    change(&mut state, 2, Op::Save);
    let call = |id, sender| json!({"update_id":id,"message":{"message_id":id,"text":"/ftcheck",
        "chat":{"id":t.chat_id,"type":"supergroup"},"from":{"id":sender,"is_bot":false}}});
    let first = call(3, 22);
    let next = call(5, 22);
    let ticket = state.claim(&t, actor, "DemoBot", &first, 11).unwrap().unwrap();
    change(&mut state, 3, Op::Save);
    let grant = Once {
        target: t.clone(), actor: actor.into(), sender_uid: Some(22),
        revision: state.latest(&t, "/ftcheck").unwrap().operation_id.clone(),
        message_id: 5, issued: 1, expires: 20,
    };
    assert!(grant.check_history(&state, &[&first], &next, 11).is_err());
    state.settle(&ticket, Outcome::Success { message_id: 4 }, 12).unwrap();
    assert_eq!(grant.check_history(&state, &[&first], &next, 11), Ok(()));
    assert!(grant.check_history(&state, &[&call(3, 23)], &next, 11).is_err());
    assert!(grant.check_history(&state, &[&first, &first], &next, 11).is_err());
    state.deliveries.get_mut(&ticket.key).unwrap().status = Phase::Unknown;
    assert!(grant.check_history(&state, &[&first], &next, 11).is_err());
}
